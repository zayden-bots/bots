mod guild_retention;
mod ledger;
mod workers;

#[tokio::main]
async fn main() -> bot_runtime::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = ledger::Command::parse(&args)?;

    let boot = bot_runtime::worker::boot().await?;
    if let Some(command) = command {
        return command.run(&boot.app.db).await;
    }
    let assembly = workers::assemble(&boot.module_ctx())?;
    boot.run(assembly).await
}
