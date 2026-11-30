//! Process management syscalls
use crate::{
    task::{exit_current_and_run_next, suspend_current_and_run_next},
    timer::get_time_us,
};

#[repr(C)]
#[derive(Debug)]
pub struct TimeVal {
    pub sec: usize,
    pub usec: usize,
}

/// task exits and submit an exit code
pub fn sys_exit(exit_code: i32) -> ! {
    trace!("[kernel] Application exited with code {}", exit_code);
    exit_current_and_run_next();
    panic!("Unreachable in sys_exit!");
}

/// current task gives up resources for other tasks
pub fn sys_yield() -> isize {
    trace!("kernel: sys_yield");
    suspend_current_and_run_next();
    0
}

/// get time with second and microsecond
pub fn sys_get_time(ts: *mut TimeVal, _tz: usize) -> isize {
    trace!("kernel: sys_get_time");
    let us = get_time_us();
    unsafe {
        *ts = TimeVal {
            sec: us / 1_000_000,
            usec: us % 1_000_000,
        };
    }
    0
}

/// 追踪当前任务的系统调用。
///
/// - `trace_request == 0`：读取 `id` 地址处的一个字节并返回
/// - `trace_request == 1`：把 `data` 的低字节写入 `id` 地址，返回 0
/// - `trace_request == 2`：返回当前任务调用 `id` 号系统调用的次数
///
/// 读写用户指针不做合法性检查，调用方需保证地址可访问。
pub fn sys_trace(trace_request: usize, id: usize, data: usize) -> isize {
    match trace_request {
        0 => unsafe { *(id as *const u8) as isize },
        1 => {
            unsafe { *(id as *mut u8) = data as u8; }
            0
        }
        2 => crate::task::TASK_MANAGER.get_syscall_count(id) as isize,
        _ => -1,
    }
}
