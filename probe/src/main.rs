//! Headless probe. Uses the exact collector and engine the desktop app uses, so
//! telemetry can be validated against netstat/Get-NetTCPConnection and the
//! database can be inspected without the UI.

use living_core::collect::Collector;
use living_core::model::{now_ms, Activity, Collection, Endpoint, Protocol, Scope};
use living_core::store::Store;
use living_core::{win, Engine};
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(index) = args.iter().position(|value| value == "--engine") {
        let seconds = args
            .get(index + 1)
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(3);
        let db = args
            .iter()
            .position(|value| value == "--db")
            .and_then(|position| args.get(position + 1))
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("living-system").join("probe.db"));
        run_engine(seconds, db);
        return;
    }

    let watch = args
        .iter()
        .position(|value| value == "--watch")
        .and_then(|position| args.get(position + 1))
        .and_then(|value| value.parse::<u64>().ok());
    let as_json = args.iter().any(|value| value == "--json");
    let as_tsv = args.iter().any(|value| value == "--tsv");
    if args.iter().any(|value| value == "--tables") {
        print_tables();
        return;
    }
    if args.iter().any(|value| value == "--cpu") {
        print_cpu();
        return;
    }
    if let Some(index) = args.iter().position(|value| value == "--load") {
        let rows = args
            .get(index + 1)
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(10_000);
        let db = args
            .iter()
            .position(|value| value == "--db")
            .and_then(|position| args.get(position + 1))
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::env::temp_dir()
                    .join("living-system")
                    .join("load-benchmark.db")
            });
        run_load(rows, db);
        return;
    }

    let mut collector = Collector::new();
    if let Some(seconds) = watch {
        let deadline = std::time::Instant::now() + Duration::from_secs(seconds);
        while std::time::Instant::now() < deadline {
            let collection = collector.collect();
            if as_tsv {
                print_tsv(&collection);
            } else {
                print_summary(&collection);
            }
            std::thread::sleep(Duration::from_millis(1500));
        }
        return;
    }
    let collection = collector.collect();
    if as_json {
        print_json(&collection);
    } else if as_tsv {
        print_tsv(&collection);
    } else {
        print_summary(&collection);
    }
}

fn print_tables() {
    let tcp = win::tcp_connections();
    let udp = win::udp_endpoints();
    println!("raw tcp rows {}", tcp.len());
    println!("raw udp rows {}", udp.len());
    println!("tcp v4 {}", tcp.iter().filter(|row| !row.v6).count());
    println!("tcp v6 {}", tcp.iter().filter(|row| row.v6).count());
    println!("udp v4 {}", udp.iter().filter(|row| !row.v6).count());
    println!("udp v6 {}", udp.iter().filter(|row| row.v6).count());
    let mut states: HashMap<u32, usize> = HashMap::new();
    for row in &tcp {
        *states.entry(row.state).or_insert(0) += 1;
    }
    let mut states: Vec<(u32, usize)> = states.into_iter().collect();
    states.sort_by_key(|value| value.0);
    for (state, count) in states {
        println!("tcp state {} = {}", state, count);
    }
}

fn print_cpu() {
    let pid = std::process::id();
    let first = win::enumerate_processes();
    let t0 = std::time::Instant::now();
    let n0 = now_ms();
    let mine = first.iter().find(|row| row.pid == pid).cloned();
    std::thread::sleep(Duration::from_millis(2000));
    let second = win::enumerate_processes();
    let elapsed = t0.elapsed();
    let n1 = now_ms();
    let mine2 = second.iter().find(|row| row.pid == pid).cloned();
    println!("pid {}", pid);
    if let (Some(a), Some(b)) = (&mine, &mine2) {
        let d_kernel = b.kernel_100ns.saturating_sub(a.kernel_100ns);
        let d_user = b.user_100ns.saturating_sub(a.user_100ns);
        let d_total = d_kernel + d_user;
        println!(
            "raw ticks: kernel {} user {} total {} (100ns units)",
            d_kernel, d_user, d_total
        );
        println!("elapsed wall: {:?} / {} ms (now_ms)", elapsed, n1 - n0);
        println!(
            "cpu seconds: {:.4} -> {:.2}% of one core",
            d_total as f64 / 10_000_000.0,
            (d_total as f64 / 10_000_000.0) / (elapsed.as_secs_f64().max(0.001)) * 100.0
        );
    } else {
        println!("own process missing from toolhelp snapshot");
    }
    let mut ranked: Vec<&win::RawProcess> = second.iter().collect();
    ranked.sort_by_key(|value| std::cmp::Reverse(value.kernel_100ns + value.user_100ns));
    println!("top cumulative cpu (100ns):");
    for row in ranked.iter().take(6) {
        println!(
            "  {:<28} pid {:<6} {}",
            row.name,
            row.pid,
            row.kernel_100ns + row.user_100ns
        );
    }
}

fn print_summary(collection: &Collection) {
    let config = win::network_config();
    println!("LIVING SYSTEM // TELEMETRY PROBE");
    println!(
        "generated_at      {}",
        living_core::model::iso_from_ms(now_ms())
    );
    println!(
        "host              {} / {}",
        config
            .as_ref()
            .map(|value| value.hostname.as_str())
            .unwrap_or("—"),
        std::env::consts::OS
    );
    println!("elevated          {}", win::is_elevated());
    println!("collection_ms     {}", collection.duration_ms);
    println!("processes         {}", collection.processes.len());
    println!("connections       {}", collection.connections.len());
    println!("duplicate_rows    {}", collection.duplicates);
    let mut tcp = 0;
    let mut udp = 0;
    let mut scopes: HashMap<&'static str, usize> = HashMap::new();
    let mut listening = 0;
    let mut active = 0;
    for connection in &collection.connections {
        match connection.protocol {
            Protocol::Tcp => tcp += 1,
            Protocol::Udp => udp += 1,
        }
        *scopes.entry(connection.scope.as_str()).or_insert(0) += 1;
        match connection.activity {
            Activity::Active => active += 1,
            _ => listening += 1,
        }
    }
    println!("tcp / udp         {} / {}", tcp, udp);
    println!("active / listen   {} / {}", active, listening);
    println!(
        "internet/lan/loop {} / {} / {}",
        scopes.get("internet").copied().unwrap_or(0),
        scopes.get("lan").copied().unwrap_or(0),
        scopes.get("loopback").copied().unwrap_or(0)
    );
    let mut per_process: HashMap<&str, usize> = HashMap::new();
    for connection in &collection.connections {
        *per_process
            .entry(connection.process_name.as_str())
            .or_insert(0) += 1;
    }
    let mut ranked: Vec<(&str, usize)> = per_process.into_iter().collect();
    ranked.sort_by_key(|value| std::cmp::Reverse(value.1));
    println!("\nTOP SOCKET OWNERS");
    for (name, count) in ranked.iter().take(12) {
        println!("{:<32} {:>5}", truncate(name, 32), count);
    }
    if !collection.errors.is_empty() {
        println!("\nERRORS");
        for error in &collection.errors {
            println!("- {}", error);
        }
    }
    if !collection.interfaces.is_empty() {
        println!("\nINTERFACES");
        for interface in &collection.interfaces {
            println!(
                "{:<28} {:<18} {}",
                truncate(&interface.name, 28),
                interface.mac,
                interface.ipv4.join(", ")
            );
            if !interface.gateways.is_empty() {
                println!("  gateway {}", interface.gateways.join(", "));
            }
        }
    }
    if let Some(config) = config {
        if !config.dns_servers.is_empty() {
            println!("\nDNS {}", config.dns_servers.join(", "));
        }
    }
    println!("\nscope legend: loopback=127.0.0.0/8, lan=private/link-local/cgnat, internet=global");
}

fn print_tsv(collection: &Collection) {
    println!("protocol\tlocal\tremote\tstate\tscope\tpid\tprocess");
    for connection in &collection.connections {
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}",
            connection.protocol.label(),
            connection.local.display(),
            connection
                .remote
                .as_ref()
                .map(|value| value.display())
                .unwrap_or_else(|| "-".to_string()),
            connection.state,
            connection.scope.as_str(),
            connection.pid,
            connection.process_name
        );
    }
}

fn print_json(collection: &Collection) {
    let processes: Vec<_> = collection
        .processes
        .iter()
        .map(|process| {
            json!({
                "key": process.key,
                "pid": process.pid,
                "parentPid": process.parent_pid,
                "name": process.name,
                "exe": process.exe,
                "cmdline": process.cmdline,
                "user": process.user,
                "created": process.created,
                "elevated": process.elevated,
                "workingSet": process.working_set,
                "identityQuality": process.identity_quality,
            })
        })
        .collect();
    let connections: Vec<_> = collection
        .connections
        .iter()
        .map(|connection| {
            json!({
                "key": connection.key,
                "protocol": connection.protocol.label(),
                "state": connection.state,
                "local": connection.local.display(),
                "remote": connection.remote.as_ref().map(|value| value.display()),
                "scope": connection.scope.as_str(),
                "activity": connection.activity.as_str(),
                "pid": connection.pid,
                "process": connection.process_name,
                "processKey": connection.process_key,
            })
        })
        .collect();
    let scopes: serde_json::Map<String, serde_json::Value> = {
        let mut map = serde_json::Map::new();
        map.insert(
            "loopback".into(),
            json!(count_scope(collection, Scope::Loopback)),
        );
        map.insert("lan".into(), json!(count_scope(collection, Scope::Lan)));
        map.insert(
            "internet".into(),
            json!(count_scope(collection, Scope::Internet)),
        );
        map
    };
    let value = json!({
        "generatedAt": now_ms(),
        "elevated": win::is_elevated(),
        "durationMs": collection.duration_ms,
        "duplicates": collection.duplicates,
        "errors": collection.errors,
        "scopes": scopes,
        "processes": processes,
        "connections": connections,
        "interfaces": collection.interfaces,
        "network": collection.network,
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&value).unwrap_or_default()
    );
}

fn count_scope(collection: &Collection, scope: Scope) -> usize {
    collection
        .connections
        .iter()
        .filter(|value| value.scope == scope)
        .count()
}

fn run_load(rows: usize, db: PathBuf) {
    use living_core::model::stable_key;
    use living_core::store::StoredConnection;
    if db.exists() {
        let _ = std::fs::remove_file(&db);
    }
    let mut store = Store::open(&db).expect("open store for load test");
    let started = std::time::Instant::now();
    let mut written = 0usize;
    let mut chunk = Vec::with_capacity(5000);
    while written < rows {
        let index = written;
        let protocol = if index.is_multiple_of(3) {
            Protocol::Udp
        } else {
            Protocol::Tcp
        };
        let state = match index % 4 {
            0 => "ESTABLISHED",
            1 => "LISTEN",
            2 => "BOUND",
            _ => "TIME_WAIT",
        };
        let local = Endpoint::new(
            format!(
                "10.{}.{}.{}",
                (index / 65536) % 200,
                (index / 256) % 256,
                index % 256
            ),
            40000 + (index % 20000) as u16,
        );
        let remote = if state == "LISTEN" {
            None
        } else {
            Some(Endpoint::new(format!("203.0.113.{}", index % 250), 443))
        };
        let pid = 1000 + (index % 600) as u32;
        let process_key = Some(format!("{}:bench", pid));
        let key = stable_key(&[
            protocol.as_str(),
            state,
            &local.address,
            &local.port.to_string(),
            &remote
                .as_ref()
                .map(|value| value.display())
                .unwrap_or_default(),
            &pid.to_string(),
            &index.to_string(),
        ]);
        chunk.push(StoredConnection {
            key,
            protocol,
            state: state.to_string(),
            local,
            remote,
            scope: Scope::Internet,
            activity: if state == "LISTEN" {
                Activity::Listening
            } else {
                Activity::Active
            },
            pid,
            process_key,
            first_seen: now_ms(),
            last_seen: now_ms(),
        });
        written += 1;
        if chunk.len() == 5000 || written == rows {
            store
                .upsert_connections(&chunk)
                .expect("insert benchmark rows");
            chunk.clear();
        }
    }
    let elapsed = started.elapsed();
    let (processes, connections, unacknowledged) = store.counts().expect("counts");
    // Closing the connection checkpoints the WAL into the main database file so
    // the reported size reflects everything that was written, not the pre-WAL size.
    drop(store);
    println!(
        "load benchmark: {} synthetic rows in {:.2} s ({:.0} rows/s)",
        rows,
        elapsed.as_secs_f64(),
        rows as f64 / elapsed.as_secs_f64().max(0.001)
    );
    println!(
        "database: {} bytes · processes {} · connections {} · unacknowledged {}",
        std::fs::metadata(&db).map(|meta| meta.len()).unwrap_or(0),
        processes,
        connections,
        unacknowledged
    );
    println!("note: this benchmark writes synthetic rows only to the given --db file; it is not telemetry.");
}

fn run_engine(seconds: u64, db: PathBuf) {
    let store = Store::open(&db).expect("open store");
    let mut engine = Engine::new(store).expect("engine");
    let deadline = std::time::Instant::now() + Duration::from_secs(seconds);
    while std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(engine.refresh_ms()));
        engine.tick().expect("tick");
    }
    let view = engine.view();
    println!(
        "{}",
        serde_json::to_string_pretty(&view).unwrap_or_default()
    );
    eprintln!(
        "engine probe: {} ticks, db {} bytes, self {:.2}% cpu, {} MB",
        seconds,
        view.metrics.db_bytes,
        view.metrics.self_cpu_percent,
        view.metrics.self_memory_bytes / (1024 * 1024)
    );
}

fn truncate(value: &str, limit: usize) -> String {
    if value.chars().count() <= limit {
        value.to_string()
    } else {
        let mut out: String = value.chars().take(limit).collect();
        out.push('…');
        out
    }
}
