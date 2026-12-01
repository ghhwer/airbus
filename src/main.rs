use airbus::app::AppService;
use airbus::bind_app_service;
use airbus::io::http_server;
use airbus::io::log;
use airbus::io::rpc_server::RpcServer;
use airbus::io::server::parse_listen;
use std::env;
use std::path::PathBuf;
use std::process;
use std::sync::Arc;

struct Cli {
    http: String,
    resources: PathBuf,
}

fn parse_args(args: &[String]) -> Result<Cli, String> {
    if args.len() < 2 {
        return Err(usage());
    }

    let mut http: Option<String> = None;
    let mut resources: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--http" => {
                i += 1;
                let spec = args
                    .get(i)
                    .ok_or_else(|| "missing value for --http".to_string())?;
                http = Some(spec.clone());
            }
            "--resources" => {
                i += 1;
                let path = args
                    .get(i)
                    .ok_or_else(|| "missing value for --resources".to_string())?;
                resources = Some(PathBuf::from(path));
            }
            other => return Err(format!("unknown argument: {other}\n{}", usage())),
        }
        i += 1;
    }

    let http = http.ok_or_else(usage)?;
    let resources = resources.ok_or_else(|| "--http requires --resources DIR".to_string())?;

    Ok(Cli { http, resources })
}

fn usage() -> String {
    "usage: airbus --http [host:]port --resources DIR".into()
}

fn main() {
    log::info("Airbus!");

    let args: Vec<String> = env::args().collect();
    let cli = match parse_args(&args) {
        Ok(c) => c,
        Err(e) => {
            log::error(&e);
            process::exit(1);
        }
    };

    let (http_host, http_port) = match parse_listen(&cli.http) {
        Ok(v) => v,
        Err(e) => {
            log::error(&e);
            process::exit(1);
        }
    };

    let app = Arc::new(AppService::new());
    let mut server = RpcServer::new();
    bind_app_service(&mut server, Arc::clone(&app));
    let server = Arc::new(server);

    let rpc = Arc::clone(&server);
    let sessions = app.sessions();
    let app_closed = Arc::clone(&app);
    if let Err(e) = http_server::serve_http(
        &http_host,
        http_port,
        &cli.resources,
        move |bytes| rpc.on_bytes(bytes),
        sessions,
        move |session_id| app_closed.on_session_closed(session_id),
    ) {
        log::error(&e);
        process::exit(1);
    }
}
