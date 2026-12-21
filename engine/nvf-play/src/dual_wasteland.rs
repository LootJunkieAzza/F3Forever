//! [design] Only configured pairs install this session. The host requests
//! the other install, never a path, executable or authored destination.
use bevy::prelude::*;
use fnv_install::{EngineHome, GameKind};
use fnv_save::passport::CharacterPassport;
use std::path::PathBuf;

#[derive(Message)]
pub struct WastelandTravelRequest {
    pub destination: GameKind,
}

#[derive(Message, Debug, Clone)]
pub struct WastelandHandoffRequest {
    pub destination: GameKind,
    pub playthrough_id: String,
    pub passport_path: Option<PathBuf>,
}

#[derive(Resource)]
pub struct DualWastelandSession {
    pub active: GameKind,
    pub home: EngineHome,
    pub id: String,
    pub incoming: Option<CharacterPassport>,
    pub banner: Option<String>,
}

pub fn install(app: &mut App, session: DualWastelandSession) {
    app.insert_resource(session)
        .add_message::<WastelandTravelRequest>()
        .add_systems(PreUpdate, connect)
        .add_systems(PostUpdate, forward);
}

fn connect(
    mut failed: Local<bool>,
    mut session: ResMut<DualWastelandSession>,
    script: Option<ResMut<crate::script::ScriptState>>,
    sim: Option<ResMut<crate::sim::SimState>>,
) {
    let Some(rt) = script.and_then(|s| s.into_inner().rt.as_mut()) else {
        return;
    };
    let Some(mut sim) = sim else { return };
    if *failed || rt.game.dual_home.is_some() {
        return;
    }
    let id = rt
        .game
        .player
        .dual_playthrough_id
        .clone()
        .unwrap_or_else(|| session.id.clone());
    if let Err(e) = rt.game.begin_dual_session(&id) {
        *failed = true;
        warn!("dual session unavailable: {e}");
        return;
    }
    if let Some(passport) = session.incoming.as_ref() {
        if let Err(e) =
            crate::script::with_world(rt, &mut sim, |rt| rt.game.apply_passport(passport))
        {
            *failed = true;
            warn!("passport import failed: {e}");
            return;
        }
    }
    session.id = id;
    rt.game.dual_home = Some(session.home.clone());
    if let Some(text) = session.banner.take() {
        rt.game.code_mod_show_message(text);
    }
}

fn forward(
    session: Res<DualWastelandSession>,
    mut choices: MessageReader<WastelandTravelRequest>,
    mut handoff: MessageWriter<WastelandHandoffRequest>,
    script: Option<ResMut<crate::script::ScriptState>>,
    sim: Option<ResMut<crate::sim::SimState>>,
) {
    if let Some(choice) = choices.read().last() {
        handoff.write(WastelandHandoffRequest {
            destination: choice.destination,
            playthrough_id: session.id.clone(),
            passport_path: None,
        });
        return;
    }
    let Some(rt) = script.and_then(|s| s.into_inner().rt.as_mut()) else {
        return;
    };
    let Some(mut sim) = sim else { return };
    if !std::mem::take(&mut rt.game.dual_travel_requested) {
        return;
    }
    let (items, companions) = session
        .incoming
        .as_ref()
        .map(|p| (p.items.clone(), p.companions.clone()))
        .unwrap_or_default();
    let saved = crate::script::with_world(rt, &mut sim, |rt| {
        rt.game.export_passport(items, companions)
    })
    .and_then(|p| p.write(&session.home, &session.id))
    .and_then(|()| CharacterPassport::path(&session.home, &session.id));
    match saved {
        Ok(path) => {
            handoff.write(WastelandHandoffRequest {
                destination: session.active.other(),
                playthrough_id: session.id.clone(),
                passport_path: Some(path),
            });
        }
        Err(e) => warn!("travel cancelled, passport export failed: {e}"),
    }
}
