//! Synthetic tests for Fallout 3 vanilla script opcodes and Vault 101 `CG00`-shaped
//! startup flow. No game data or machine-specific paths.

#[path = "common/mod.rs"]
mod common;

use common::{record, sub, tes4, top, u32s, unit, z};
use fnv_esm::{LoadOrder, Plugin, Schema};
use fnv_game::data::GameData;
use fnv_game::functions::{self, Kind};
use fnv_game::game::{Game, GameConfig, InstKey};
use fnv_game::source_compile;
use fnv_script::compile::{compile, Env, FormInfo, Seed};
use fnv_script::unit::{RefSlot, VarType};
use fnv_script::{FunctionTable, VarDecl};
use fnv_sim::{FormId, FormStore, RefTable, SimConfig, World};
use serde_json::Value as Json;
use std::path::Path;

struct EmptyEnv;
impl Env for EmptyEnv {
    fn form(&self, _editor_id: &str) -> Option<FormInfo> {
        None
    }
    fn info(&self, _form: u32) -> Option<FormInfo> {
        None
    }
    fn editor_id(&self, _form: u32) -> Option<String> {
        None
    }
    fn local_form(&self, _local: u32) -> Option<u32> {
        None
    }
    fn script_vars(&self, _form: u32) -> Option<Vec<VarDecl>> {
        None
    }
}

struct QuestEnv {
    edid: &'static str,
    form: u32,
    vars: Vec<VarDecl>,
}
impl Env for QuestEnv {
    fn form(&self, editor_id: &str) -> Option<FormInfo> {
        editor_id.eq_ignore_ascii_case(self.edid).then_some(FormInfo { form: self.form, sig: *b"QUST" })
    }
    fn info(&self, form: u32) -> Option<FormInfo> {
        (form == self.form).then_some(FormInfo { form: self.form, sig: *b"QUST" })
    }
    fn editor_id(&self, form: u32) -> Option<String> {
        (form == self.form).then(|| self.edid.to_string())
    }
    fn local_form(&self, local: u32) -> Option<u32> {
        Some(local)
    }
    fn script_vars(&self, form: u32) -> Option<Vec<VarDecl>> {
        (form == self.form).then(|| self.vars.clone())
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

#[test]
fn sin_and_tan_opcodes_are_in_catalogue_and_registry() {
    let (_schema, table, _json) = load_schema_and_table();
    for (op, name) in [(0x121Cu16, "Sin"), (0x121Eu16, "Tan")] {
        let entry = table.get(op).unwrap_or_else(|| panic!("0x{op:04X} ({name}) missing from functions.json"));
        assert!(entry.name.eq_ignore_ascii_case(name), "0x{op:04X} expected {name}, got {}", entry.name);
        assert!(
            matches!(functions::lookup(op), Some(Kind::Impl(_))),
            "0x{op:04X} ({name}) must have a registered Impl handler"
        );
    }
}

#[test]
fn sin_and_tan_bytecode_executes_without_source_compile_fallback() {
    let (schema, table, fjson) = load_schema_and_table();

    let src = "\
scn Fo3TrigTestScript
float s1
float s2
float t1
float t2
begin GameMode
    set s1 to Sin 30
    set s2 to Sin 0.5 1
    set t1 to Tan 45
    set t2 to Tan 1 1
end
";
    let compiled = compile(src, &table, &EmptyEnv, None);
    assert!(compiled.errors().next().is_none(), "compile errors: {:?}", compiled.diags);
    let scpt = record(
        b"SCPT",
        0,
        0x00001001,
        &[
            sub(b"EDID", z("Fo3TrigTestScript")),
            sub(b"SCTX", src.as_bytes().to_vec()),
        ]
        .into_iter()
        .chain(unit(
            1,
            &compiled.bytes,
            &[(1, "s1", 0), (2, "s2", 0), (3, "t1", 0), (4, "t2", 0)],
            &[],
        ))
        .collect::<Vec<_>>(),
    );
    let qust = record(
        b"QUST",
        0,
        0x00001002,
        &[
            sub(b"EDID", z("Fo3TrigTestQuest")),
            sub(b"DATA", [vec![1, 0, 0, 0], 0.01f32.to_le_bytes().to_vec()].concat()),
            sub(b"SCRI", u32s(&[0x00001001])),
        ],
    );
    let mut bytes = tes4();
    bytes.extend(top(b"SCPT", &scpt));
    bytes.extend(top(b"QUST", &qust));

    let plugin = Plugin::parse(&bytes, "SynthFO3.esm".into()).expect("parse plugin");
    let plugins = [plugin];
    let lo = LoadOrder::new(&plugins).expect("load order");
    let refs = RefTable::build(&lo, &schema);
    let forms = FormStore::build(&lo, &schema);
    let data = GameData::build(&lo, &schema, table.clone(), &fjson, &refs);

    assert!(
        data.source_units.is_empty(),
        "0x121C (Sin) and 0x121E (Tan) must execute from bytecode, got source_units: {:?}",
        data.source_units
    );
    let uid = *data.scripts.get(&FormId(0x00001001)).expect("script present");
    assert!(!source_compile::calls_unknown(&data.unit(uid).program, &table));

    let mut g = Game::new(&data, World::new(&forms, &refs, SimConfig::default()), GameConfig::default());
    g.start_quest(FormId(0x00001002));
    g.frames(2);

    let inst = InstKey::Quest { quest: FormId(0x00001002) };
    let vars = &g.instances.get(&inst).expect("quest instance").vars;
    let get = |idx: u16| vars.get(&idx).expect("var exists").num();
    assert!((get(1) - 0.5).abs() < 1e-4, "Sin 30 = {}", get(1));
    assert!((get(2) - 30.0).abs() < 1e-3, "Sin 0.5 1 (asin) = {}", get(2));
    assert!((get(3) - 1.0).abs() < 1e-4, "Tan 45 = {}", get(3));
    assert!((get(4) - 45.0).abs() < 1e-3, "Tan 1 1 (atan) = {}", get(4));

    assert!(
        !g.events.iter().any(|e| matches!(
            e.kind,
            fnv_game::trace::EventKind::Unhandled { .. } | fnv_game::trace::EventKind::CallFailed { .. }
        )),
        "unexpected trace errors: {:?}",
        g.events
    );
}

#[test]
fn compiler_emits_observed_opcodes_for_sin_and_tan() {
    let (_schema, table, _json) = load_schema_and_table();
    let src = "\
scn CompileTrigTest
float a
float b
begin GameMode
    set a to Sin 30
    set b to Tan 1 1
end
";
    let compiled = compile(src, &table, &EmptyEnv, None);
    assert!(compiled.errors().next().is_none(), "compile errors: {:?}", compiled.diags);
    let decoded = compiled.decode(&table);
    assert_eq!(decoded.report.raw_total(), 0);
    assert!(!source_compile::calls_unknown(&decoded.program, &table));

    let mut seen = Vec::new();
    for block in &decoded.program.blocks {
        for stmt in &block.body {
            if let fnv_script::Stmt::Set { expr, .. } = stmt {
                for tok in &expr.0 {
                    if let fnv_script::Token::Call { call } = tok {
                        seen.push(call.opcode);
                    }
                }
            }
        }
    }
    assert_eq!(seen, vec![0x121C, 0x121E]);
}

#[test]
fn start_quest_script_advances_stages_across_menu_and_game_mode() {
    let (schema, table, fjson) = load_schema_and_table();
    // Our own test script: the menu block sets the quest's first stage once, that stage
    // moves on to stage 10, stage 10 arms a countdown, and the game block sets stage 20
    // when the countdown has run out.
    let src = "\
scn SynthStartQuestScript
float wait
short armed
begin MenuMode
    if GetStage SynthStartQuest < 10
        SetStage SynthStartQuest 0
    endif
end
begin GameMode
    if armed == 1
        set wait to wait - GetSecondsPassed
        if wait <= 0
            SetStage SynthStartQuest 20
        endif
    endif
end
";
    let scpt_vars = vec![
        VarDecl { index: 1, name: "wait".into(), ty: VarType::FloatOrRef },
        VarDecl { index: 2, name: "armed".into(), ty: VarType::Int },
    ];
    let env = QuestEnv { edid: "SynthStartQuest", form: 0x00002002, vars: scpt_vars.clone() };
    let scpt_refs = vec![RefSlot::Form(0x00002002)];
    let compiled_main = compile(
        src,
        &table,
        &env,
        Some(Seed {
            variables: &scpt_vars,
            refs: &scpt_refs,
            unknown_calls: false,
        }),
    );
    assert!(compiled_main.errors().next().is_none(), "main compile: {:?}", compiled_main.diags);

    let scpt = record(
        b"SCPT",
        0,
        0x00002001,
        &[sub(b"EDID", z("SynthStartQuestScript"))]
            .into_iter()
            .chain(unit(
                1,
                &compiled_main.bytes,
                &[(1, "wait", 0), (2, "armed", 1)],
                &[0x00002002],
            ))
            .collect::<Vec<_>>(),
    );

    let s0 = compile("SetStage SynthStartQuest 10\n", &table, &env, None);
    let s10 = compile("set SynthStartQuest.wait to 0.2\nset SynthStartQuest.armed to 1\n", &table, &env, None);
    let s20 = compile("set SynthStartQuest.armed to 0\nKillQuestUpdates\nSetPCToddler 1\nSetPCYoung 1\n", &table, &env, None);
    assert!(s0.errors().next().is_none(), "s0 compile: {:?}", s0.diags);
    assert!(s10.errors().next().is_none(), "s10 compile: {:?}", s10.diags);
    assert!(s20.errors().next().is_none(), "s20 compile: {:?}", s20.diags);

    let stage_subs = |idx: i16, c: &fnv_script::compile::Compiled| -> Vec<_> {
        let mut v = vec![sub(b"INDX", idx.to_le_bytes().to_vec()), sub(b"QSDT", vec![0])];
        let refs: Vec<u32> = c
            .refs
            .iter()
            .filter_map(|r| match r {
                RefSlot::Form(f) => Some(*f),
                _ => None,
            })
            .collect();
        v.extend(unit(0, &c.bytes, &[], &refs));
        v
    };

    let mut q_subs = vec![
        sub(b"EDID", z("SynthStartQuest")),
        sub(b"DATA", [vec![0, 0, 0, 0], 0.01f32.to_le_bytes().to_vec()].concat()),
        sub(b"SCRI", u32s(&[0x00002001])),
    ];
    q_subs.extend(stage_subs(0, &s0));
    q_subs.extend(stage_subs(10, &s10));
    q_subs.extend(stage_subs(20, &s20));

    let mut bytes = tes4();
    bytes.extend(top(b"SCPT", &scpt));
    bytes.extend(top(b"QUST", &record(b"QUST", 0, 0x00002002, &q_subs)));

    let plugin = Plugin::parse(&bytes, "SynthStartQuest.esm".into()).expect("parse plugin");
    let plugins = [plugin];
    let lo = LoadOrder::new(&plugins).expect("load order");
    let refs = RefTable::build(&lo, &schema);
    let forms = FormStore::build(&lo, &schema);
    let data = GameData::build(&lo, &schema, table, &fjson, &refs);

    let cfg = GameConfig { frame_seconds: 0.05, ..GameConfig::default() };
    let mut g = Game::new(&data, World::new(&forms, &refs, SimConfig::default()), cfg);
    let quest = FormId(0x00002002);
    assert!(g.start_chargen_quest(quest));
    assert_eq!(g.quest_state(quest).stage(), 10, "MenuMode must trigger stage 0 -> stage 10");

    g.frames(10);
    assert_eq!(g.quest_state(quest).stage(), 20, "GameMode countdown must advance the quest to stage 20");
    assert!(g.player.young, "SetPCYoung 1 must set player.young");
    assert!(g.player.toddler, "SetPCToddler 1 must set player.toddler");
    assert_eq!(g.ui.quest_updates_killed, 1, "KillQuestUpdates must increment counter");
}

#[test]
fn which_service_menu_ctda_evaluates_zero_without_unhandled_opcode() {
    use fnv_game::cond::{self, Cmp, Condition, Operand, ParamTypes, RunOn, WHICH_SERVICE_MENU};
    use serde_json::json;

    let (schema, table, fjson) = load_schema_and_table();
    let types = ParamTypes::from_catalogue(&fjson);
    let raw = json!({
        "type": 0x00,
        "comparison_value_raw": 1.0f32.to_bits(),
        "function": WHICH_SERVICE_MENU,
        "parameter1_raw": 0,
        "parameter2_raw": 0,
        "run_on": 0,
        "reference_raw": 0,
    });
    let parsed = cond::parse(&raw, &types, &|l| Some(l)).expect("parse WhichServiceMenu CTDA");
    assert_eq!(parsed.function, 0x0143);
    assert_eq!(parsed.opcode(), 0x1143);
    assert!(parsed.params.is_empty(), "WhichServiceMenu takes 0 params");
    assert_eq!(parsed.cmp, Cmp::Eq);
    assert_eq!(parsed.rhs, Operand::Value(1.0));
    assert_eq!(parsed.run_on, RunOn::Subject);

    let bytes = tes4();
    let plugin = Plugin::parse(&bytes, "Fallout3.esm".into()).expect("parse plugin");
    let plugins = [plugin];
    let lo = LoadOrder::new(&plugins).expect("load order");
    let refs = RefTable::build(&lo, &schema);
    let forms = FormStore::build(&lo, &schema);
    let data = GameData::build(&lo, &schema, table, &fjson, &refs);
    let mut g = Game::new(&data, World::new(&forms, &refs, SimConfig::default()), GameConfig::default());

    let eq1 = g.eval_conditions(&[parsed], Some(FormId::PLAYER_REF), None, "INFO 0x000200F4");
    assert_eq!(eq1.len(), 1);
    assert_eq!(eq1[0].value, 0.0);
    assert!(!eq1[0].passed);

    let eq0 = Condition { cmp: Cmp::Eq, or: false, run_on: RunOn::Subject, function: WHICH_SERVICE_MENU, params: Vec::new(), rhs: Operand::Value(0.0) };
    let r0 = g.eval_conditions(&[eq0], Some(FormId::PLAYER_REF), None, "INFO 0x000200F4");
    assert_eq!(r0[0].value, 0.0);
    assert!(r0[0].passed);
    let unhandled: Vec<_> = g
        .events
        .iter()
        .filter(|e| format!("{e:?}").contains("Unhandled") || format!("{e:?}").contains("0x1143"))
        .collect();
    assert!(unhandled.is_empty(), "unexpected unhandled events: {unhandled:?}");
}
