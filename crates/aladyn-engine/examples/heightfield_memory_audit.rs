//! Reproducible allocator-level probes for the persistent Heightfield architecture audit.
//! Measures requested heap bytes only; it does not measure RSS, fragmentation, GPU memory, or stack usage.
use aladyn_engine::brush::materials::{LedgerTilePlane, StrokeInkLedger};
use aladyn_engine::canvas::{SparseTile, SparseTileGrid, TILE_BYTE_SIZE_RGBA8, TILE_SIZE};
use aladyn_engine::infra::CowBuffer;
use aladyn_engine::utils::PixelFormat;
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::sync::atomic::{AtomicIsize, Ordering};

struct Meter;
static LIVE_BYTES: AtomicIsize = AtomicIsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            LIVE_BYTES.fetch_add(layout.size() as isize, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE_BYTES.fetch_sub(layout.size() as isize, Ordering::Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, new_size: usize) -> *mut u8 {
        let next = System.realloc(ptr, old, new_size);
        if !next.is_null() {
            LIVE_BYTES.fetch_add(new_size as isize - old.size() as isize, Ordering::Relaxed);
        }
        next
    }
}

#[global_allocator]
static ALLOCATOR: Meter = Meter;

fn live() -> isize {
    LIVE_BYTES.load(Ordering::Relaxed)
}

fn report(label: &str, before: isize, after: isize) {
    println!(
        "{label}: {} bytes ({:.2} KiB)",
        after - before,
        (after - before) as f64 / 1024.0
    );
}

fn audit() {
    history_retention_trial();
    ledger_capacity_trials();
    println!(
        "sizeof SparseTile={} bytes",
        std::mem::size_of::<SparseTile>()
    );
    println!(
        "sizeof CowBuffer={} bytes",
        std::mem::size_of::<CowBuffer>()
    );
    println!(
        "sizeof LedgerTilePlane={} bytes ({:.2} KiB)",
        std::mem::size_of::<LedgerTilePlane>(),
        std::mem::size_of::<LedgerTilePlane>() as f64 / 1024.0
    );
    println!(
        "RGBA8 tile payload={} bytes ({:.2} KiB)",
        TILE_BYTE_SIZE_RGBA8,
        TILE_BYTE_SIZE_RGBA8 as f64 / 1024.0
    );
    println!(
        "one f32 height channel={} bytes ({:.2} KiB)",
        TILE_SIZE * TILE_SIZE * 4,
        (TILE_SIZE * TILE_SIZE * 4) as f64 / 1024.0
    );
    println!(
        "one f16 height channel={} bytes ({:.2} KiB)",
        TILE_SIZE * TILE_SIZE * 2,
        (TILE_SIZE * TILE_SIZE * 2) as f64 / 1024.0
    );

    let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let before_tile = live();
    grid.get_or_create_mutable_tile(0, 0)[0] = 255;
    report("one allocated RGBA8 tile", before_tile, live());

    let mut rgba16_grid = SparseTileGrid::new(PixelFormat::RGBA16);
    println!(
        "RGBA16 enum currently allocates tile payload={} bytes",
        rgba16_grid.get_or_create_mutable_tile(0, 0).len()
    );
    std::hint::black_box(&mut rgba16_grid);

    let before_clones = live();
    let _history_snapshot = grid.clone_cow();
    let _base_snapshot = grid.clone_cow();
    let mut scratch = grid.clone_cow();
    report(
        "three COW grid-map clones (one tile shared)",
        before_clones,
        live(),
    );

    let before_detach = live();
    scratch.get_or_create_mutable_tile(0, 0)[1] = 128;
    report(
        "first write to shared tile (COW detach)",
        before_detach,
        live(),
    );

    let mut ledger = StrokeInkLedger::new();
    let before_ledger = live();
    std::hint::black_box(ledger.get_or_create_plane(0, 0));
    report(
        "one StrokeInkLedger plane incl. map bucket",
        before_ledger,
        live(),
    );

    let mut opacity_planes: HashMap<u32, Box<[u8; TILE_SIZE * TILE_SIZE]>> = HashMap::new();
    let before_opacity = live();
    opacity_planes.insert(0, Box::new([0; TILE_SIZE * TILE_SIZE]));
    report(
        "one swept-oil opacity plane incl. map bucket",
        before_opacity,
        live(),
    );

    let before_aux_drop = live();
    ledger.clear();
    opacity_planes.clear();
    report(
        "release plane payloads via clear (map capacity retained)",
        before_aux_drop,
        live(),
    );

    println!(
        "document grid allocated_bytes reports={} bytes",
        grid.allocated_bytes()
    );
    println!(
        "scratch grid allocated_bytes reports={} bytes",
        scratch.allocated_bytes()
    );
}

fn ledger_capacity_trials() {
    for count in [1usize, 2, 3, 4, 5, 8, 16] {
        let before = live();
        let mut ledger = StrokeInkLedger::new();
        for x in 0..count {
            std::hint::black_box(ledger.get_or_create_plane(x as i32, 0));
        }
        report(
            &format!("inline ledger map with {count} plane(s)"),
            before,
            live(),
        );
        drop(ledger);

        let before_boxed = live();
        let mut boxed: HashMap<u32, Box<LedgerTilePlane>> = HashMap::new();
        for x in 0..count {
            boxed.insert(x as u32, Box::new(LedgerTilePlane::new(x as i32, 0)));
        }
        report(
            &format!("boxed ledger map with {count} plane(s)"),
            before_boxed,
            live(),
        );
        drop(boxed);
    }
}
fn history_retention_trial() {
    let mut current = SparseTileGrid::new(PixelFormat::RGBA8);
    current.get_or_create_mutable_tile(0, 0)[0] = 1;
    let before = live();
    let mut history = Vec::with_capacity(50);
    for version in 0..50u8 {
        history.push(current.clone_cow());
        let mut next = current.clone_cow();
        next.get_or_create_mutable_tile(0, 0)[0] = version.wrapping_add(2);
        current = next;
    }
    report(
        "50 snapshots + current; delta excludes pre-existing base tile",
        before,
        live(),
    );
    println!(
        "theoretical 51 RGBA8 payloads={} bytes ({:.2} MiB)",
        51 * TILE_BYTE_SIZE_RGBA8,
        (51 * TILE_BYTE_SIZE_RGBA8) as f64 / (1024.0 * 1024.0)
    );
    std::hint::black_box((&history, &current));
}
fn main() {
    std::thread::Builder::new()
        .name("heightfield-audit".into())
        .stack_size(16 * 1024 * 1024)
        .spawn(audit)
        .unwrap()
        .join()
        .unwrap();
}
