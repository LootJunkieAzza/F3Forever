//! [design] Session boundary for the optional dual save. A Code Mod selects
//! portable records and resolves keys to destination objects, including followers.
//! The engine neither guesses aliases nor chooses who can travel.
use crate::{actor_values::SKILLS, chargen::SpecialSheet, Game};
use fnv_save::passport::{CharacterPassport, PortableCompanion, PortableItem};
use fnv_sim::FormId;

impl Game<'_> {
    /// Opt into a paired playthrough before allocating temporary inventory handles.
    pub fn begin_dual_session(&mut self, id: &str) -> Result<(), String> {
        fnv_save::check_name(id).map_err(|e| e.to_string())?;
        if !self.temp_refs.is_empty()
            || self
                .player
                .dual_playthrough_id
                .as_deref()
                .is_some_and(|prior| prior != id)
        {
            return Err("cannot change playthrough in an active session".into());
        }
        self.player.dual_playthrough_id = Some(id.into());
        Ok(())
    }

    /// Snapshot permanent player progress and the transfer list supplied by the caller.
    pub fn export_passport(
        &mut self,
        items: Vec<PortableItem>,
        companions: Vec<PortableCompanion>,
    ) -> Result<CharacterPassport, String> {
        if self.player.dual_playthrough_id.is_none() {
            return Err("dual session required".into());
        }
        let p = CharacterPassport {
            origin: self.game_kind(),
            special: SpecialSheet::of_player(self).values,
            skills: self.player.skill_points.clone(),
            level: self
                .player
                .level
                .unwrap_or_else(|| i32::from(self.world.config().player_level)),
            xp: self.player.xp,
            items,
            companions,
        };
        p.validate()?;
        Ok(p)
    }

    /// Apply progress after the destination player exists. Descriptors remain
    /// available to the caller for local item and actor resolution.
    pub fn apply_passport(&mut self, p: &CharacterPassport) -> Result<(), String> {
        if self.player.dual_playthrough_id.is_none() {
            return Err("dual session required".into());
        }
        p.validate()?;
        if p.skills.keys().any(|code| !SKILLS.contains(code)) {
            return Err("unknown skill code".into());
        }
        SpecialSheet::new(p.special).apply(self);
        // Points in a skill the destination does not use (Big Guns in New Vegas) are kept
        // as they are, unused there, so they are still there on the way back [design].
        self.player.skill_points.clone_from(&p.skills);
        self.player.level = Some(p.level);
        self.world.set_player_level(p.level as u16);
        self.player.xp = p.xp;
        Ok(())
    }

    /// Bind an already resolved teammate. Missing aggression means preserve
    /// current behavior. An absent script switch does not make a teammate passive.
    pub fn bind_portable_companion(
        &mut self,
        actor: FormId,
        transfer: &PortableCompanion,
    ) -> Result<(), String> {
        if self.player.dual_playthrough_id.is_none() || !self.is_teammate(actor) {
            return Err("a resolved dual-session teammate is required".into());
        }
        let aggressive = transfer
            .aggressive
            .unwrap_or_else(|| !self.is_passive_teammate(actor));
        self.companions.dual_wheel_states.insert(
            actor,
            crate::companion_wheel::ModCompanionState {
                waiting: transfer.waiting,
                aggressive,
                ..Default::default()
            },
        );
        Ok(())
    }
}
