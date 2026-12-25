use activity::ActivityModule;
use ai::AiModule;
use bot_runtime::{Assembly, BotError, ModuleList};
use leaderboard::LeaderboardModule;
use milestones::MilestonesModule;
use party::{PartyModule, Rating};
use profile::ProfileModule;
use punishment::PunishmentModule;
use zayden_core::ModuleCtx;

use crate::persona;

pub fn assemble(cx: &ModuleCtx<'_>) -> Result<Assembly, BotError> {
    let mut list = ModuleList::default();
    list.try_add(AiModule::from_config(cx, persona::PERSONA, persona::WORLD));
    list.add(PartyModule::new(Rating::Adult));
    list.add(LeaderboardModule::new());
    list.add(MilestonesModule::new());
    list.add(ProfileModule::new());
    list.add(PunishmentModule::new());
    list.add(ActivityModule);
    list.finish()
}
