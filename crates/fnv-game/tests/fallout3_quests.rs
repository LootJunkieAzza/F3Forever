//! Synthetic regression tests for native Fallout 3 quest script semantics.
//! No game data or machine-specific paths.

#[path = "common/mod.rs"]
mod common;

use common::{record, sub, tes4, top, u32s, unit, z};
use fnv_esm::{LoadOrder, Plugin, Schema};
use fnv_game::data::GameData;
use fnv_game::functions::misc::dlc_start_message;
use fnv_game::game::{Game, GameConfig};
use fnv_game::trace::EventKind;
use fnv_script::compile::{compile, Env, FormInfo};
use fnv_script::unit::RefSlot;
use fnv_script::{FunctionTable, VarDecl};
use fnv_sim::{FormId, FormStore, RefTable, SimConfig, World};
use serde_json::Value as Json;
use std::path::Path;

struct StaticEnv {
    forms: Vec<(&'static str, u32, [u8; 4])>,
}

impl Env for StaticEnv {
    fn form(&self, editor_id: &str) -> Option<FormInfo> {
        self.forms
            .iter()
            .find(|(e, _, _)| e.eq_ignore_ascii_case(editor_id))
            .map(|(_, f, s)| FormInfo { form: *f, sig: *s })
    }
    fn info(&self, form: u32) -> Option<FormInfo> {
        self.forms
            .iter()
            .find(|(_, f, _)| *f == form)
            .map(|(_, f, s)| FormInfo { form: *f, sig: *s })
    }
    fn editor_id(&self, form: u32) -> Option<String> {
        self.forms
            .iter()
            .find(|(_, f, _)| *f == form)
            .map(|(e, _, _)| (*e).to_string())
    }
    fn local_form(&self, local: u32) -> Option<u32> {
        Some(local)
    }
    fn script_vars(&self, _form: u32) -> Option<Vec<VarDecl>> {
        None
    }
}

fn load_schema_and_table() -> (Schema, FunctionTable, Json) {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let schema = Schema::load_dir(repo.join("schemas/fnv")).expect("schema");
    let path = repo.join("schemas/script/functions.json");
    let table = FunctionTable::load(&path).expect("function table");
    let json: Json = serde_json::from_slice(&std::fs::read(&path).expect("read functions.json"))
        .expect("parse functions.json");
    (schema, table, json)
}

fn build_plugin_with_faction_and_npc() -> Vec<u8> {
    let fact = record(
        b"FACT",
        0,
        0x00003001,
        &[
            sub(b"EDID", z("SynthCrimeFaction")),
            // Track Crime flag = 0x0100 (256) in FACT DATA (u16 LE).
            sub(b"DATA", 256u16.to_le_bytes().to_vec()),
        ],
    );
    let mut snam = 0x00003001u32.to_le_bytes().to_vec();
    snam.extend([0, 0, 0, 0]);
    let npc = record(
        b"NPC_",
        0,
        0x00003002,
        &[sub(b"EDID", z("SynthShorty")), sub(b"SNAM", snam)],
    );
    let mut achr_data = vec![0u8; 24];
    achr_data[0..4].copy_from_slice(&0.0f32.to_le_bytes());
    let achr = record(
        b"ACHR",
        0x00000400, // persistent
        0x00003003,
        &[
            sub(b"EDID", z("SynthTargetREF")),
            sub(b"NAME", u32s(&[0x00003002])),
            sub(b"DATA", achr_data),
        ],
    );
    let cell_fid = 0x00003010u32;
    let cell = record(
        b"CELL",
        0,
        cell_fid,
        &[sub(b"EDID", z("SynthCell")), sub(b"DATA", vec![1])],
    );
    let cell_children = common::group(cell_fid.to_le_bytes(), 6, &common::group(cell_fid.to_le_bytes(), 8, &achr));
    let cell_body = [cell, cell_children].concat();
    let mut bytes = tes4();
    bytes.extend(top(b"FACT", &fact));
    bytes.extend(top(b"NPC_", &npc));
    bytes.extend(top(b"CELL", &common::group(0u32.to_le_bytes(), 2, &common::group(0u32.to_le_bytes(), 3, &cell_body))));
    bytes
}

#[test]
fn clear_actors_factions_player_enemy_flag_accepts_zero_arg_calling_ref() {
    let (schema, table, fjson) = load_schema_and_table();
    let env = StaticEnv {
        forms: vec![
            ("SynthCrimeFaction", 0x00003001, *b"FACT"),
            ("SynthTargetREF", 0x00003003, *b"REFR"),
        ],
    };

    // Raw SCDA bytecode of a reference call with no arguments, the 0-argument
    // calling-reference form of the function, in this engine's own encoding:
    // `1C 00 01 00 CA 11 00 00` = ref 1 (`SynthTargetREF`).ClearActorsFactionsPlayerEnemyFlag (0 args).
    let raw_bytes: Vec<u8> = vec![0x1C, 0x00, 0x01, 0x00, 0xCA, 0x11, 0x00, 0x00];
    let mut q_subs = vec![
        sub(b"EDID", z("SynthFlagQuest")),
        sub(b"DATA", [vec![0, 0, 0, 0], 0.01f32.to_le_bytes().to_vec()].concat()),
        sub(b"INDX", 45i16.to_le_bytes().to_vec()),
        sub(b"QSDT", vec![0]),
    ];
    q_subs.extend(unit(0, &raw_bytes, &[], &[0x00003003]));

    // Also compile the 1-argument catalogue form in stage 46.
    let explicit = compile("ClearActorsFactionsPlayerEnemyFlag SynthTargetREF\n", &table, &env, None);
    assert!(explicit.errors().next().is_none(), "compile errors: {:?}", explicit.diags);
    let refs46: Vec<u32> = explicit
        .refs
        .iter()
        .filter_map(|r| match r {
            RefSlot::Form(f) => Some(*f),
            _ => None,
        })
        .collect();
    q_subs.push(sub(b"INDX", 46i16.to_le_bytes().to_vec()));
    q_subs.push(sub(b"QSDT", vec![0]));
    q_subs.extend(unit(0, &explicit.bytes, &[], &refs46));

    let mut bytes = build_plugin_with_faction_and_npc();
    bytes.extend(top(b"QUST", &record(b"QUST", 0, 0x00003004, &q_subs)));

    let plugin = Plugin::parse(&bytes, "SynthFO3MS01.esm".into()).expect("parse plugin");
    let plugins = [plugin];
    let lo = LoadOrder::new(&plugins).expect("load order");
    let refs = RefTable::build(&lo, &schema);
    let forms = FormStore::build(&lo, &schema);
    let data = GameData::build(&lo, &schema, table, &fjson, &refs);

    let mut g = Game::new(&data, World::new(&forms, &refs, SimConfig::default()), GameConfig::default());
    let faction = FormId(0x00003001);
    let quest = FormId(0x00003004);

    // 0-arg calling-ref form (MS01 stage 45 / Anchorage DLC02ElevSwitchAboveSCRIPT).
    g.player.enemy_of.insert(faction);
    assert!(g.player.enemy_of.contains(&faction));
    assert!(g.set_stage(quest, 45));
    assert!(
        !g.player.enemy_of.contains(&faction),
        "0-arg calling-ref ClearActorsFactionsPlayerEnemyFlag must clear crime faction enemy flag"
    );
    assert!(
        !g.events.iter().any(|e| matches!(e.kind, EventKind::CallFailed { .. })),
        "unexpected call failures: {:?}",
        g.events
    );

    // 1-arg explicit-ref form (catalogue signature).
    g.player.enemy_of.insert(faction);
    assert!(g.player.enemy_of.contains(&faction));
    assert!(g.set_stage(quest, 46));
    assert!(
        !g.player.enemy_of.contains(&faction),
        "1-arg explicit ClearActorsFactionsPlayerEnemyFlag must continue clearing crime faction enemy flag"
    );
    assert!(
        !g.events.iter().any(|e| matches!(e.kind, EventKind::CallFailed { .. })),
        "unexpected call failures: {:?}",
        g.events
    );
}

#[test]
fn fo3_dlc_start_messages_are_recognized() {
    for edid in [
        "DLC01DownloadMessage",
        "DLC02StartMessage",
        "DLC03StartMessage",
        "DLC04StartMessage",
        "DLC05StartMessage",
    ] {
        assert!(dlc_start_message(edid), "{edid} should be recognized as a DLC start message");
    }
    assert!(!dlc_start_message("DLC04DuchessNoTravel"));
    assert!(!dlc_start_message("CG00ChooseSexMessage"));
}
