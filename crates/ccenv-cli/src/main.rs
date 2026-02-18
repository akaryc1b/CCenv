// ccenv CLI — Claude Code Plugin Environment Manager

mod cli;
mod display;

use clap::{CommandFactory, Parser};
use clap_complete::generate;
use cli::{
    Cli, Commands, ComponentCommands, EnvCommands, McpCommands, MdCommands, PluginCommands,
    ProjectCommands, TemplateCommands,
};

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"))
        .format_timestamp(None)
        .init();

    let cli = Cli::parse();

    let result = match cli.command {
        Commands::Init => cli::env_commands::init(),
        Commands::Create {
            name,
            from,
            empty,
            description,
        } => cli::env_commands::create(&name, from.as_deref(), empty, description.as_deref()),
        Commands::Use { name } => cli::env_commands::use_env(&name),
        Commands::List => cli::env_commands::list(),
        Commands::Current => cli::env_commands::current(),
        Commands::Delete { name, force } => cli::env_commands::delete(&name, force),
        Commands::Snapshot => cli::env_commands::snapshot(),

        // M4: Advanced commands
        Commands::Rename { old_name, new_name } => {
            cli::advanced_commands::rename(&old_name, &new_name)
        }
        Commands::Clone {
            source,
            target,
            exclude,
            only,
            strip_plugin,
            description,
        } => cli::advanced_commands::clone_env(
            &source,
            &target,
            exclude.as_deref(),
            only.as_deref(),
            strip_plugin.as_deref(),
            description.as_deref(),
        ),
        Commands::Diff { env1, env2 } => cli::advanced_commands::diff(&env1, &env2),
        Commands::Doctor => cli::advanced_commands::doctor_cmd(),
        Commands::Export { name, output } => {
            cli::advanced_commands::export(&name, output.as_deref())
        }
        Commands::Import { file, name } => cli::advanced_commands::import(&file, name.as_deref()),
        Commands::Completions { shell } => {
            let mut cmd = Cli::command();
            generate(shell, &mut cmd, "ccenv", &mut std::io::stdout());
            Ok(())
        }

        // M5: Backup/Restore/Template
        Commands::Backup { output } => cli::advanced_commands::backup(output.as_deref()),
        Commands::Restore { file } => cli::advanced_commands::restore(&file),
        Commands::Template(cmd) => match cmd {
            TemplateCommands::List => cli::advanced_commands::template_list(),
            TemplateCommands::Apply {
                template_name,
                env_name,
            } => cli::advanced_commands::template_apply(&template_name, &env_name),
        },

        // CLAUDE.md commands
        Commands::Md(cmd) => match cmd {
            MdCommands::Show => cli::md_commands::show(),
            MdCommands::Stats => cli::md_commands::stats(),
            MdCommands::EditUser { content, from_file } => {
                cli::md_commands::edit_user(content.as_deref(), from_file.as_deref())
            }
        },

        // Plugin commands
        Commands::Plugin(cmd) => match cmd {
            PluginCommands::Scan => cli::plugin_commands::scan(),
            PluginCommands::List => cli::plugin_commands::list(),
            PluginCommands::Info { plugin_id } => cli::plugin_commands::info(&plugin_id),
            PluginCommands::Enable { plugin_id } => cli::plugin_commands::enable(&plugin_id),
            PluginCommands::Disable { plugin_id } => cli::plugin_commands::disable(&plugin_id),
            PluginCommands::Remove { plugin_id } => cli::plugin_commands::remove(&plugin_id),
            PluginCommands::Sync => cli::plugin_commands::sync(),
        },

        // Env namespace (alternative)
        Commands::Env(command) => match command {
            EnvCommands::Init => cli::env_commands::init(),
            EnvCommands::Create {
                name,
                from,
                empty,
                description,
            } => cli::env_commands::create(&name, from.as_deref(), empty, description.as_deref()),
            EnvCommands::Use { name } => cli::env_commands::use_env(&name),
            EnvCommands::List => cli::env_commands::list(),
            EnvCommands::Current => cli::env_commands::current(),
            EnvCommands::Delete { name, force } => cli::env_commands::delete(&name, force),
            EnvCommands::Snapshot => cli::env_commands::snapshot(),
        },

        // Project-level commands
        Commands::Project(cmd) => match cmd {
            ProjectCommands::Use { name } => cli::project_commands::use_env(&name),
            ProjectCommands::Snapshot { name } => cli::project_commands::snapshot(&name),
            ProjectCommands::Status => cli::project_commands::status(),
        },

        // Component commands
        Commands::Component(cmd) => match cmd {
            ComponentCommands::List { env } => cli::component_commands::list(env.as_deref()),
            ComponentCommands::Copy {
                from,
                to,
                components,
                overwrite,
            } => cli::component_commands::copy(&from, &to, &components, overwrite),
            ComponentCommands::Enable { path } => cli::component_commands::enable_component(&path),
            ComponentCommands::Disable { path } => {
                cli::component_commands::disable_component(&path)
            }
        },

        // MCP commands
        Commands::Mcp(cmd) => match cmd {
            McpCommands::List => cli::mcp_commands::list(),
            McpCommands::Enable { name } => cli::mcp_commands::enable(&name),
            McpCommands::Disable { name } => cli::mcp_commands::disable(&name),
            McpCommands::Copy {
                names,
                all,
                from,
                to,
                overwrite,
            } => cli::mcp_commands::copy(&names, all, &from, &to, overwrite),
        },
    };

    if let Err(e) = result {
        display::print_error(&e);
        std::process::exit(1);
    }
}
