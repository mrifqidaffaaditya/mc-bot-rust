mod net;
mod packet_processors;
mod packet_utils;
mod protocol;
mod states;

use std::collections::HashMap;
use std::env;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, ToSocketAddrs};
use std::thread;
use std::time::{Duration, Instant};

use libdeflater::{CompressionLvl, Compressor, Decompressor};
use mio::net::TcpStream;
use mio::{event, Events, Interest, Poll, Token};
use rand::prelude::*;
use uuid::Uuid;

use crate::packet_utils::Buf;
use crate::states::{login, play, status};

#[cfg(unix)]
use {mio::net::UnixStream, std::path::PathBuf};

const SHOULD_MOVE: bool = true;
const ACTION_TICK_INTERVAL: u32 = 4;
const MESSAGES: &[&str] = &["This is a chat message!", "Wow", "Server = on?"];

#[cfg(unix)]
const UDS_PREFIX: &str = "unix://";

#[derive(Clone, Debug)]
struct Config {
    address: Address,
    handshake_host: String,
    handshake_port: u16,
    count: u32,
    threads: u32,
    protocol_version: u32,
    join_rate: Option<f64>,
    status_only: bool,
}

fn print_usage(program: &str) {
    #[cfg(unix)]
    println!(
        "usage: {} <ip:port or unix:///path> <count> [threads] [--protocol <ver>] [--rate <bots/s>] [--status]",
        program
    );
    #[cfg(not(unix))]
    println!(
        "usage: {} <ip:port> <count> [threads] [--protocol <ver>] [--rate <bots/s>] [--status]",
        program
    );
    println!("example: {} 127.0.0.1:25565 500 --rate 10", program);
    println!(
        "example: {} 127.0.0.1:25565 1 --status --protocol {}",
        program,
        protocol::DEFAULT_PROTOCOL_VERSION
    );
}

fn parse_address(raw: &str) -> Result<(Address, String, u16), String> {
    #[cfg(unix)]
    if let Some(socket_path) = raw.strip_prefix(UDS_PREFIX) {
        return Ok((
            Address::Unix(PathBuf::from(socket_path)),
            String::new(),
            0,
        ));
    }

    let (host, port) = if let Some(rest) = raw.strip_prefix('[') {
        let end = rest
            .find(']')
            .ok_or_else(|| format!("invalid IPv6 address: {}", raw))?;
        let host = &rest[..end];
        let port = match rest.get(end + 1..) {
            Some(s) if s.is_empty() => 25565,
            Some(s) => s
                .strip_prefix(':')
                .ok_or_else(|| format!("invalid port separator in {}", raw))?
                .parse::<u16>()
                .map_err(|_| format!("invalid port in {}", raw))?,
            None => 25565,
        };
        (host.to_owned(), port)
    } else if let Some((host, port_str)) = raw.rsplit_once(':') {
        let port = port_str
            .parse::<u16>()
            .map_err(|_| format!("invalid port: {}", port_str))?;
        (host.to_owned(), port)
    } else {
        (raw.to_owned(), 25565)
    };

    let socket_addr = (host.as_str(), port)
        .to_socket_addrs()
        .map_err(|e| format!("failed to resolve {}: {}", raw, e))?
        .next()
        .ok_or_else(|| format!("no socket address found for {}", raw))?;

    Ok((Address::Tcp(socket_addr), host, port))
}

fn parse_args() -> Result<Option<Config>, String> {
    let args: Vec<String> = env::args().collect();
    let program = args
        .first()
        .cloned()
        .unwrap_or_else(|| "rust-mc-bot".to_owned());

    if args.len() < 3 {
        print_usage(&program);
        return Ok(None);
    }

    let mut positional = Vec::new();
    let mut protocol_version = protocol::DEFAULT_PROTOCOL_VERSION;
    let mut join_rate: Option<f64> = None;
    let mut status_only = false;

    let mut iter = args.into_iter().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--status" => status_only = true,
            "--protocol" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "missing value for --protocol".to_owned())?;
                protocol_version = value
                    .parse::<u32>()
                    .map_err(|_| format!("invalid protocol version: {}", value))?;
            }
            "--rate" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "missing value for --rate".to_owned())?;
                let parsed = value
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .ok_or_else(|| format!("invalid join rate (must be > 0): {}", value))?;
                join_rate = Some(parsed);
            }
            "--help" | "-h" => {
                print_usage(&program);
                return Ok(None);
            }
            _ => positional.push(arg),
        }
    }

    if positional.len() < 2 {
        print_usage(&program);
        return Ok(None);
    }

    let (address, handshake_host, handshake_port) = parse_address(&positional[0])?;
    let count = positional[1]
        .parse::<u32>()
        .map_err(|_| format!("invalid bot count: {}", positional[1]))?;

    let default_threads = num_cpus::get().max(1) as u32;
    let threads = match positional.get(2) {
        Some(raw) => raw
            .parse::<u32>()
            .map_err(|_| format!("invalid thread count: {}", raw))?
            .max(1),
        None => default_threads,
    };

    Ok(Some(Config {
        address,
        handshake_host,
        handshake_port,
        count: if status_only { 1 } else { count },
        threads: if status_only { 1 } else { threads },
        protocol_version,
        join_rate,
        status_only,
    }))
}

fn main() -> io::Result<()> {
    let config = match parse_args() {
        Ok(Some(cfg)) => cfg,
        Ok(None) => return Ok(()),
        Err(msg) => {
            eprintln!("error: {}", msg);
            std::process::exit(1);
        }
    };

    if config.count == 0 {
        return Ok(());
    }

    match config.join_rate {
        Some(rate) => println!(
            "starting {} bot(s) across {} thread(s) (protocol {}, rate {:.2} bots/s)",
            config.count, config.threads, config.protocol_version, rate
        ),
        None => println!(
            "starting {} bot(s) across {} thread(s) (protocol {}, unlimited rate)",
            config.count, config.threads, config.protocol_version
        ),
    }

    let count_per_thread = config.count / config.threads;
    let mut remainder = config.count % config.threads;
    let mut name_offset = 0u32;

    let mut handles = Vec::with_capacity(config.threads as usize);
    for thread_idx in 0..config.threads {
        let mut thread_count = count_per_thread;
        if remainder > 0 {
            remainder -= 1;
            thread_count += 1;
        }
        if thread_count == 0 {
            continue;
        }

        let cfg = config.clone();
        let offset = name_offset;
        handles.push(thread::spawn(move || {
            start_bots(thread_idx, thread_count, offset, cfg);
        }));
        name_offset += thread_count;
    }

    for handle in handles {
        let _ = handle.join();
    }

    Ok(())
}

pub struct Compression {
    compressor: Compressor,
    decompressor: Decompressor,
}

pub struct Bot {
    pub token: Token,
    pub stream: Stream,
    pub name: String,
    pub id: u32,
    pub entity_id: u32,
    /// Negative means compression is disabled; >= 0 enables compression at that threshold.
    pub compression_threshold: i32,
    pub state: ProtocolState,
    pub kicked: bool,
    pub teleported: bool,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub buffering_buf: Buf,
    pub joined: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolState {
    Status,
    Login,
    Config,
    Play,
}

fn start_bot(bot: &mut Bot, compression: &mut Compression, cfg: &Config) {
    bot.joined = true;
    bot.stream.set_ops();

    let next_state = if cfg.status_only {
        protocol::intent::STATUS
    } else {
        protocol::intent::LOGIN
    };

    let handshake = login::write_handshake_packet(
        cfg.protocol_version,
        &cfg.handshake_host,
        cfg.handshake_port,
        next_state,
    );
    bot.send_packet(handshake, compression);

    if cfg.status_only {
        bot.state = ProtocolState::Status;
        bot.send_packet(status::write_status_request(), compression);
    } else {
        let uuid = Uuid::new_v4().as_u128();
        bot.send_packet(login::write_login_start_packet(&bot.name, uuid), compression);
        println!("bot \"{}\" connecting", bot.name);
    }
}

fn start_bots(thread_idx: u32, count: u32, name_offset: u32, cfg: Config) {
    let mut poll = Poll::new().expect("failed to create poll instance");
    let mut events = Events::with_capacity((count as usize).saturating_mul(4).max(16));
    let mut bots: HashMap<Token, Bot> = HashMap::with_capacity(count as usize);

    let per_thread_interval = cfg
        .join_rate
        .map(|rate| Duration::from_secs_f64(cfg.threads as f64 / rate));
    let mut next_spawn = per_thread_interval
        .map(|interval| Instant::now() + interval.mul_f64(thread_idx as f64 / cfg.threads as f64));
    let mut spawned = 0u32;

    let mut packet_buf = Buf::with_capacity(4096);
    let mut uncompressed_buf = Buf::with_capacity(4096);
    let mut compression = Compression {
        compressor: Compressor::new(CompressionLvl::default()),
        decompressor: Decompressor::new(),
    };

    let tick_duration = Duration::from_millis(50);
    let mut tick_counter = 0u32;

    loop {
        let tick_start = Instant::now();

        if spawned < count && next_spawn.map_or(true, |t| tick_start >= t) {
            let registry = poll.registry();

            while spawned < count && next_spawn.map_or(true, |t| tick_start >= t) {
                let id = spawned;
                let token = Token(id as usize);
                let name = format!("Bot_{}", name_offset + id);

                let stream = match cfg.address.connect() {
                    Ok(s) => s,
                    Err(err) => {
                        eprintln!("{} failed to connect: {}", name, err);
                        spawned += 1;
                        if let (Some(next), Some(interval)) = (&mut next_spawn, per_thread_interval)
                        {
                            *next += interval;
                        }
                        continue;
                    }
                };

                let mut bot = Bot {
                    token,
                    stream,
                    name,
                    id,
                    entity_id: 0,
                    compression_threshold: -1,
                    state: if cfg.status_only {
                        ProtocolState::Status
                    } else {
                        ProtocolState::Login
                    },
                    kicked: false,
                    teleported: false,
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                    buffering_buf: Buf::with_capacity(512),
                    joined: false,
                };

                if let Err(err) = registry.register(
                    &mut bot.stream,
                    bot.token,
                    Interest::READABLE | Interest::WRITABLE,
                ) {
                    eprintln!("{} failed to register socket: {}", bot.name, err);
                } else {
                    bots.insert(token, bot);
                }

                spawned += 1;
                if let (Some(next), Some(interval)) = (&mut next_spawn, per_thread_interval) {
                    *next += interval;
                }
            }
        }

        if let Err(err) = poll.poll(&mut events, Some(tick_duration)) {
            eprintln!("poll error: {}", err);
            break;
        }

        for event in events.iter() {
            if let Some(bot) = bots.get_mut(&event.token()) {
                if event.is_writable() && !bot.joined {
                    start_bot(bot, &mut compression, &cfg);
                }
                if event.is_readable() && bot.joined {
                    net::process_packet(
                        bot,
                        &mut packet_buf,
                        &mut uncompressed_buf,
                        &mut compression,
                    );
                }
            }
        }

        let mut to_remove = Vec::new();
        let mut rng = rand::thread_rng();

        for bot in bots.values_mut() {
            if bot.kicked {
                to_remove.push(bot.token);
                continue;
            }

            if !cfg.status_only && SHOULD_MOVE && bot.state == ProtocolState::Play && bot.teleported
            {
                bot.x += rng.gen_range(-0.5..=0.5);
                bot.z += rng.gen_range(-0.5..=0.5);
                bot.send_packet(play::write_current_pos(bot), &mut compression);

                if (tick_counter.wrapping_add(bot.id)) % ACTION_TICK_INTERVAL == 0 {
                    match rng.gen_range(0..=4u8) {
                        0 => {
                            if let Some(message) = MESSAGES.choose(&mut rng) {
                                bot.send_packet(play::write_chat_message(message), &mut compression);
                            }
                        }
                        1 => {
                            bot.send_packet(play::write_animation(rng.gen()), &mut compression);
                        }
                        2 => {
                            let action = if rng.gen() { 1 } else { 0 };
                            bot.send_packet(
                                play::write_entity_action(bot.entity_id, action, 0),
                                &mut compression,
                            );
                        }
                        3 => {
                            let action = if rng.gen() { 3 } else { 4 };
                            bot.send_packet(
                                play::write_entity_action(bot.entity_id, action, 0),
                                &mut compression,
                            );
                        }
                        4 => {
                            bot.send_packet(
                                play::write_held_slot(rng.gen_range(0..9)),
                                &mut compression,
                            );
                        }
                        _ => {}
                    }
                }
            }
        }

        for token in to_remove {
            if let Some(bot) = bots.remove(&token) {
                println!("{} disconnected", bot.name);
            }
        }

        if spawned >= count && bots.is_empty() {
            break;
        }

        let elapsed = tick_start.elapsed();
        if elapsed < tick_duration {
            thread::sleep(tick_duration - elapsed);
        }

        tick_counter = tick_counter.wrapping_add(1);
    }
}

#[derive(Clone, Debug)]
pub enum Address {
    #[cfg(unix)]
    Unix(PathBuf),
    Tcp(SocketAddr),
}

impl Address {
    pub fn connect(&self) -> io::Result<Stream> {
        match self {
            #[cfg(unix)]
            Address::Unix(path) => UnixStream::connect(path).map(Stream::Unix),
            Address::Tcp(address) => TcpStream::connect(*address).map(Stream::Tcp),
        }
    }
}

pub enum Stream {
    #[cfg(unix)]
    Unix(UnixStream),
    Tcp(TcpStream),
}

impl Stream {
    pub fn set_ops(&mut self) {
        if let Stream::Tcp(stream) = self {
            let _ = stream.set_nodelay(true);
        }
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            #[cfg(unix)]
            Stream::Unix(s) => s.read(buf),
            Stream::Tcp(s) => s.read(buf),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            #[cfg(unix)]
            Stream::Unix(s) => s.write(buf),
            Stream::Tcp(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            #[cfg(unix)]
            Stream::Unix(s) => s.flush(),
            Stream::Tcp(s) => s.flush(),
        }
    }
}

impl event::Source for Stream {
    fn register(
        &mut self,
        registry: &mio::Registry,
        token: Token,
        interests: Interest,
    ) -> io::Result<()> {
        match self {
            #[cfg(unix)]
            Stream::Unix(s) => s.register(registry, token, interests),
            Stream::Tcp(s) => s.register(registry, token, interests),
        }
    }

    fn reregister(
        &mut self,
        registry: &mio::Registry,
        token: Token,
        interests: Interest,
    ) -> io::Result<()> {
        match self {
            #[cfg(unix)]
            Stream::Unix(s) => s.reregister(registry, token, interests),
            Stream::Tcp(s) => s.reregister(registry, token, interests),
        }
    }

    fn deregister(&mut self, registry: &mio::Registry) -> io::Result<()> {
        match self {
            #[cfg(unix)]
            Stream::Unix(s) => s.deregister(registry),
            Stream::Tcp(s) => s.deregister(registry),
        }
    }
}
