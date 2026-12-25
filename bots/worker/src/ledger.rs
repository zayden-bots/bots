use activity::ledger;
use bot_runtime::BotError;
use contracts::Projection;
use counting::CountingProjection;
use gold_star::GoldStarProjection;
use levels::LevelsProjection;
use sqlx::PgPool;

/// Every table besides `stat_values` that adds up activity.
pub(crate) fn projections() -> Vec<Box<dyn Projection>> {
    vec![
        Box::new(LevelsProjection),
        Box::new(CountingProjection),
        Box::new(GoldStarProjection),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Command {
    Check,
    Rebuild,
}

impl Command {
    /// `None` without arguments: run the worker.
    pub(crate) fn parse(args: &[String]) -> Result<Option<Self>, BotError> {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match args.as_slice() {
            [] => Ok(None),
            ["ledger", "check"] => Ok(Some(Self::Check)),
            ["ledger", "rebuild"] => Ok(Some(Self::Rebuild)),
            _ => Err(BotError::Other(
                "usage: worker [ledger check | ledger rebuild]".to_owned(),
            )),
        }
    }

    /// `check` fails when a table doesn't match, so a script can tell.
    pub(crate) async fn run(self, pool: &PgPool) -> Result<(), BotError> {
        let projections = projections();
        let changed = match self {
            Self::Check => ledger::check(pool, &projections).await,
            Self::Rebuild => ledger::rebuild(pool, &projections).await,
        }
        .map_err(|e| BotError::Other(e.to_string()))?;

        if changed.is_empty() {
            println!("every total matches the ledger");
            return Ok(());
        }
        let found = match self {
            Self::Check => "rows that don't match",
            Self::Rebuild => "rows rebuilt",
        };
        for table in &changed {
            println!("{}: {found}: {}", table.table, table.rows);
        }
        match self {
            Self::Check => {
                Err(BotError::Other("totals don't match the ledger".to_owned()))
            },
            Self::Rebuild => Ok(()),
        }
    }
}
