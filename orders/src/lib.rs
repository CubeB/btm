#![no_std]
#![allow(clippy::missing_safety_doc)]
#![allow(non_snake_case)]

mod api;
mod gettype;
mod hooks;
mod kinds;
mod kinds_a;
mod kinds_b;
mod kinds_c;
mod mem;
mod names;
mod ord;
mod otable;
mod rt;
mod slots;
mod tables;

use core::ptr::read_volatile;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

/// Keeps the `env.__indirect_function_table` import (ABI 9.1): a function pointer read once.
static KEEP: [extern "C" fn(u32) -> i32; 1] = [GetOrderFlags];

#[no_mangle]
pub extern "C" fn Apply(ev: u32, size: u32) -> i32 {
    ord::enter();
    let r = slots::apply(ev, size);
    ord::clear_scratch();
    r as i32
}

#[no_mangle]
pub extern "C" fn RunOrders(unit: u32) {
    ord::enter();
    slots::run_orders(unit);
    ord::clear_scratch();
}

#[no_mangle]
pub extern "C" fn RunSecondaryOrders(unit: u32) {
    ord::enter();
    slots::run_secondary_orders(unit);
    ord::clear_scratch();
}

#[no_mangle]
pub extern "C" fn GetOrderFlags(unit: u32) -> i32 {
    let _ = unsafe { read_volatile(&KEEP[0]) };
    slots::get_order_flags(unit) as i32
}

#[no_mangle]
pub extern "C" fn GetOrderType(mode: i32, unit: u32, target: u32, pos: u32) -> i32 {
    ord::enter();
    let r = gettype::get_order_type(mode as u32, unit, target, pos);
    ord::clear_scratch();
    r as i32
}

#[no_mangle]
pub extern "C" fn MissionTypeFromName(name: u32) -> i32 {
    gettype::mission_type_from_name(name) as i32
}

#[no_mangle]
pub extern "C" fn RegisterAllOrderTypes() {
    slots::register_all_order_types();
}

#[no_mangle]
pub extern "C" fn ExpandGroupCommand(cmd: u32, size: u32) -> i32 {
    ord::enter();
    let r = slots::expand_group_command(cmd, size);
    ord::clear_scratch();
    r as i32
}
