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
    /// The destination's travel save in this playthrough, to go on from (`--load`);
    /// `None` starts a new game there (its first visit).
    pub resume: Option<PathBuf>,
}

#[derive(Resource)]
pub struct DualWastelandSession {
    pub active: GameKind,
    pub home: EngineHome,
    pub id: String,
    pub incoming: Option<CharacterPassport>,
    pub banner: Option<String>,
    /// A travel waiting for the departing game's travel save ([`forward`]).
    pub departing: Option<Departure>,
}

/// A travel asked for: the departing game is saved first, and the handoff waits for that
/// save to be on disk [design].
#[derive(Debug, Clone)]
pub struct Departure {
    pub destination: GameKind,
    pub passport: PathBuf,
    pub save: PathBuf,
}

/// The travel save of `kind` in playthrough `id`: one file per game, beside the passport
/// in the playthrough's own folder (`<home>/saves/dual/<id>/`), so it never shows in the
/// save list and the other game's never overwrites it [design].
pub fn travel_save(home: &EngineHome, id: &str, kind: GameKind) -> Result<PathBuf, String> {
    fnv_save::check_name(id).map_err(|e| e.to_string())?;
    Ok(home.dual_saves().join(id).join(format!("travel-{}.{}", kind.wasteland_slug(), fnv_save::EXTENSION)))
}

pub fn install(app: &mut App, session: DualWastelandSession) {
    app.insert_resource(session)
        .add_message::<WastelandTravelRequest>()
        .add_message::<crate::save::SaveRequest>()
        .add_message::<crate::save::SaveDone>()
        .add_systems(PreUpdate, connect)
        .add_systems(PostUpdate, forward);
}

fn connect(
    mut gave_up: Local<bool>,
    mut session: ResMut<DualWastelandSession>,
    script: Option<ResMut<crate::script::ScriptState>>,
    sim: Option<ResMut<crate::sim::SimState>>,
) {
    let Some(rt) = script.and_then(|s| s.into_inner().rt.as_mut()) else {
        return;
    };
    let Some(mut sim) = sim else { return };
    if rt.game.dual_home.is_some() || *gave_up {
        return;
    }
    let id = rt
        .game
        .player
        .dual_playthrough_id
        .clone()
        .unwrap_or_else(|| session.id.clone());
    if let Err(e) = rt.game.begin_dual_session(&id) {
        // Said once: it fails the same way every frame after.
        warn!("dual session unavailable: {e}");
        *gave_up = true;
        return;
    }
    if let Some(passport) = session.incoming.as_ref() {
        if let Err(e) =
            crate::script::with_world(rt, &mut sim, |rt| rt.game.apply_passport(passport))
        {
            warn!("passport import failed: {e}");
            *gave_up = true;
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
    mut session: ResMut<DualWastelandSession>,
    mut choices: MessageReader<WastelandTravelRequest>,
    mut handoff: MessageWriter<WastelandHandoffRequest>,
    mut save: MessageWriter<crate::save::SaveRequest>,
    mut saved: MessageReader<crate::save::SaveDone>,
    script: Option<ResMut<crate::script::ScriptState>>,
    sim: Option<ResMut<crate::sim::SimState>>,
) {
    if let Some(choice) = choices.read().last() {
        handoff.write(WastelandHandoffRequest {
            destination: choice.destination,
            playthrough_id: session.id.clone(),
            passport_path: None,
            resume: None,
        });
        return;
    }
    // A travel under way leaves once its save is written; a save that could not be made
    // (not now, or failed) cancels it, so no progress is left behind.
    if let Some(dep) = session.departing.clone() {
        let Some(done) = saved.read().filter(|d| d.path == dep.save).last().cloned() else {
            return;
        };
        session.departing = None;
        match done.result {
            Ok(()) => {
                let resume = travel_save(&session.home, &session.id, dep.destination).ok().filter(|p| p.is_file());
                info!(
                    "dual: travel to {} ({})",
                    dep.destination.wasteland_slug(),
                    resume.as_ref().map_or("a new game there".into(), |p| format!("going on from {}", p.display()))
                );
                handoff.write(WastelandHandoffRequest {
                    destination: dep.destination,
                    playthrough_id: session.id.clone(),
                    passport_path: Some(dep.passport),
                    resume,
                });
            }
            Err(e) => warn!("dual: travel cancelled, the game could not be saved first: {e}"),
        }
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
    let passport = crate::script::with_world(rt, &mut sim, |rt| {
        rt.game.export_passport(items, companions)
    })
    .and_then(|p| p.write(&session.home, &session.id))
    .and_then(|()| CharacterPassport::path(&session.home, &session.id));
    let departure = passport.and_then(|passport| {
        let save = travel_save(&session.home, &session.id, session.active)?;
        Ok(Departure { destination: session.active.other(), passport, save })
    });
    match departure {
        Ok(dep) => {
            save.write(crate::save::SaveRequest {
                name: dep.save.display().to_string(),
                kind: fnv_save::SaveKind::Manual,
            });
            session.departing = Some(dep);
        }
        Err(e) => warn!("travel cancelled, passport export failed: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_game_has_its_own_travel_save_in_the_playthrough_folder() {
        let home = EngineHome::new(PathBuf::from("sample-home"));
        let fo3 = travel_save(&home, "sample", GameKind::Fallout3).unwrap();
        let fnv = travel_save(&home, "sample", GameKind::FalloutNV).unwrap();
        assert_ne!(fo3, fnv);
        for p in [&fo3, &fnv] {
            assert_eq!(p.parent(), Some(home.dual_saves().join("sample").as_path()));
        }
        assert!(travel_save(&home, "../escape", GameKind::Fallout3).is_err());
    }
}
