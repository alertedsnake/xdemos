//!
//! a little program to run xscreensaver hacks
//!
use clap::Parser;
use ctrlc;
use nix::unistd::Pid;
use nix::sys::signal::{self, Signal};
use std::fs::read_to_string;
use rand::Rng;
use rand::seq::SliceRandom;
use std::process::Command;
use std::time::Duration;
use x11rb::COPY_DEPTH_FROM_PARENT;
use x11rb::connection::Connection;
use x11rb::errors::ReplyOrIdError;
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;
use wait_timeout::ChildExt;

extern crate pretty_env_logger;
mod cli;

const HACKS: &[&str] = &[
    "coral",
    "interference --speed 10 --radius 459 --count 12 --ncolors 235 --hue 192 --color-shift 255",
    "penetrate",
    "phosphor --scale 4",
    "scooter",
    "whirlwindwarp",
    "apple2 --basic",
    "pong",
    "xanalogtv",
    "wormhole --zspeed 5",
    "filmleader",
    "marbling",
    "sproingies",
    "flurry",
    "atunnel --delay 0 --no-texture --wireframe",
    "blocktube --no-wireframe --texture --fog",
    "flyingtoasters",
    "glmatrix --no-rotate",
    "polytopes",
    "antinspect",
    "crackberg",
    "fliptext",
    "timetunnel --no-logo",
    "glschool --fog --no-drawbbox",
    "cubicgrid",
    "skytentacles",
    "unknownpleasures",
    "cityflow",
    "projectiveplane",
    "energystream",
    "hexstrut",
    "raverhoop",
    "splodesic",
    "esper",
    "maze3d --speed 0.763 --drop-acid",
    "gravitywell --resolution 1.548",
    "gibson",
    "hextrail",
    "cubocteversion",
];

fn load_hacks(filename: String) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut result = Vec::new();

    for line in read_to_string(filename).unwrap().lines() {
        result.push(line.to_string())
    }
    Ok(result)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    pretty_env_logger::init();

    let opts = cli::Args::parse();

    ctrlc::set_handler(move || {
        println!("exiting");
        std::process::exit(0);
    })
    .expect("Error setting Ctrl-C handler");


    // load our hack list
    let mut hacks: Vec<Vec<String>> = Vec::new();

    if let Some(ref hacklist) = opts.hacks {
        match load_hacks(hacklist.to_string()) {
            Ok(filedata) => {
                for cmd in filedata {
                    let parts : Vec<&str> = cmd.split(" ").collect();
                    hacks.push(parts.iter().map(|x| {x.to_string()}).collect());
                }
            },
            Err(e) => return Err(e),
        };
    }
    // otherwise load the default
    else {
        for cmd in HACKS {
            let parts : Vec<&str> = cmd.split(" ").collect();
            hacks.push(parts.iter().map(|x| {x.to_string()}).collect());
        }
    }

    // one-hack mode treats the cli arguments as the string to run
    if !opts.hack.is_empty() {
        let _result = run_hack(opts.hack, 0, 0);
        return Ok(());
    }

    // the rest is for cycling through hacks

    // Create the window we'll run hacks in
    let (conn, screen_num) = x11rb::connect(None).unwrap();
    let win_id = match create_window(&opts, &conn, screen_num) {
        Ok(i) => i,
        Err(err) => {
            log::error!("win: {:?}", err);
            std::process::exit(1);
        }
    };
    conn.flush()?;

    let mut num = 0;

    // randomize if asked
    if opts.randomize {
        println!("Randomizing hacks");
        num = rand::thread_rng().gen_range(0..hacks.len());
        hacks.shuffle(&mut rand::thread_rng());
    }

    loop {
        println!("Playing hack #{:?}", num);
        let hack: Vec<String> = hacks[num].to_vec();
        match run_hack(hack, win_id, opts.timeout) {
            Ok(b) => {
                // if this is true we should simply exit
                if b {
                    return Ok(());
                }
            },
            Err(e) => {
                log::error!("error: {:?}", e);
            },
        };

        // move onto the next hack, or back to 0
        num += 1;
        if num >= hacks.len() {
            num = 0;
        }
    }
}

///
/// Parse a geometry x,y to values.
/// input: 1280x720
/// output: 1280, 720
///
fn geo_to_xy(geostring: String) -> (u16, u16) {
    let geo : Vec<&str> = geostring.split("x").collect();
    let geo_x :u16 = match geo[0].parse() {
        Ok(s) => s,
        Err(e) => {
            log::error!("Failed to parse geometry {}, {:?}", geostring, e);
            1280
        },
    };
    let geo_y :u16 = match geo[1].parse() {
        Ok(s) => s,
        Err(e) => {
            log::error!("Failed to parse geometry {}, {:?}", geostring, e);
            720
        },
    };
    (geo_x, geo_y)
}

///
/// Create a new X window we'll run the hacks into
///
fn create_window(opts: &cli::Args, conn: &RustConnection, screen_num: usize) -> Result<Window, ReplyOrIdError> {
    // parse geometry flag into x,y ints
    let (geo_x, geo_y) = geo_to_xy(opts.geometry.clone());

    let screen = &conn.setup().roots[screen_num];
    let win_id = conn.generate_id()?;
    conn.create_window(
        COPY_DEPTH_FROM_PARENT,
        win_id,
        screen.root,
        0,
        0,
        geo_x,
        geo_y,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new().background_pixel(screen.white_pixel),
    )?;
    conn.map_window(win_id)?;

    // push this window behind others
    //let _result = push_behind(conn, win_id);
    let cfg = ConfigureWindowAux::default().stack_mode(StackMode::BELOW);
    conn.configure_window(win_id, &cfg)?;

    Ok(win_id)
}

///
/// runs our xscreensaver "hack"
///
fn run_hack(hack: Vec<String>, win_id: u32, timeout: u64) -> Result<bool, Box<dyn std::error::Error>> {

    // create command
    let mut cmd = hack.clone();
    cmd[0] = cmd[0].to_lowercase();

    let hackname = cmd[0].clone();

    // set the full path to the command
    cmd[0] = format!("/usr/libexec/xscreensaver/{}", cmd[0]);

    // add extra options
    if win_id > 0 {
        cmd.push("--window-id".to_string());
        cmd.push(format!("{}", win_id));
    }
    else {
        cmd.push("--window".to_string());
    }

    log::info!("running hack: {}", cmd.join(" "));

    // run hack
    let mut child = match Command::new(&cmd[0]).args(&cmd[1..]).spawn() {
        Ok(s) => s,
        Err(err) => {
            log::error!("hack {} error: {:?}", hackname, err);
            return Ok(false);
        }
    };

    // kill after timeout
    let status_code: Option<i32>;
    if timeout > 0 {
        let timeout = Duration::from_secs(timeout);
        status_code = match child.wait_timeout(timeout).unwrap() {
            Some(status) => status.code(),
            None => {

                // send the hack a SIGTERM
                signal::kill(
                    Pid::from_raw(child.id().try_into().unwrap()),
                    Signal::SIGTERM).unwrap();
                log::info!("hack {} timeout", hackname);
                child.wait().unwrap().code()
            }
        };
    }
    // if no timeout, just wait for it
    else {
        status_code = child.wait().unwrap().code();
    }

    // handle the status code
    match status_code {
        Some(code) => {
            if code == 255 {
                // this happens when we close the X window, we should
                // just exit if this happens *and* end the loop
                return Ok(true)
            }
            else if code != 0 {
                // normal sane exit
                log::warn!("hack {} exited: {}", hackname, code);
            }
        },
        None => {}
    };
    Ok(false)
}
