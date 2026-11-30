//! Process management syscalls
use crate::mm::{PageTable, PTEFlags, VirtAddr};
use crate::task::{
    change_program_brk, current_user_token, exit_current_and_run_next,
    suspend_current_and_run_next, TASK_MANAGER,
};
use crate::timer::get_time_us;

#[repr(C)]
#[derive(Debug)]
pub struct TimeVal {
    pub sec: usize,
    pub usec: usize,
}

/// task exits and submit an exit code
pub fn sys_exit(_exit_code: i32) -> ! {
    trace!("kernel: sys_exit");
    exit_current_and_run_next();
    panic!("Unreachable in sys_exit!");
}

/// current task gives up resources for other tasks
pub fn sys_yield() -> isize {
    trace!("kernel: sys_yield");
    suspend_current_and_run_next();
    0
}

/// YOUR JOB: get time with second and microsecond
/// HINT: You might reimplement it with virtual memory management.
/// HINT: What if [`TimeVal`] is splitted by two pages ?
pub fn sys_get_time(ts: *mut TimeVal, _tz: usize) -> isize {
    // 只取一次时间，避免 sec/usec 来自两个不同时刻
    let us = get_time_us();
    let tv = TimeVal {
        sec: us / 1_000_000,
        usec: us % 1_000_000,
    };
    // 把本地 TimeVal 看成 16 字节
    let src = unsafe {
        core::slice::from_raw_parts(
            &tv as *const TimeVal as *const u8,
            core::mem::size_of::<TimeVal>(),
        )
    };
    // 借当前任务的用户页表
    let page_table = PageTable::from_token(current_user_token());
    let mut written = 0;
    let mut va = ts as usize;
    while written < src.len() {
        let vaddr = VirtAddr::from(va);
        // 地址 -> 页号 -> PTE
        let pte = match page_table.translate(vaddr.floor()) {
            Some(pte) => pte,
            None => return -1,
        };
        let offset = vaddr.page_offset();
        // 这一页还能写多少字节，最多把剩下的写完
        let chunk = core::cmp::min(4096 - offset, src.len() - written);
        pte.ppn().get_bytes_array()[offset..offset + chunk]
            .copy_from_slice(&src[written..written + chunk]);
        va += chunk;
        written += chunk;
    }
    0
}

/// Trace the syscall of the current task.
///
/// - `trace_request == 0`: read one byte from user address `id`
/// - `trace_request == 1`: write the low byte of `data` to user address `id`
/// - `trace_request == 2`: return the syscall count of syscall `id`
pub fn sys_trace(trace_request: usize, id: usize, data: usize) -> isize {
    trace!("kernel: sys_trace");
    let page_table = PageTable::from_token(current_user_token());
    let vaddr = VirtAddr::from(id);
    match trace_request {
        0 => match page_table.translate(vaddr.floor()) {
            Some(pte) if pte.readable() && pte.flags().contains(PTEFlags::U) => {
                pte.ppn().get_bytes_array()[vaddr.page_offset()] as isize
            }
            _ => -1,
        },
        1 => match page_table.translate(vaddr.floor()) {
            Some(pte) if pte.writable() && pte.flags().contains(PTEFlags::U) => {
                pte.ppn().get_bytes_array()[vaddr.page_offset()] = data as u8;
                0
            }
            _ => -1,
        },
        2 => TASK_MANAGER.get_syscall_count(id) as isize,
        _ => -1,
    }
}

/// Map anonymous memory with length `len` at `start`.
pub fn sys_mmap(start: usize, len: usize, prot: usize) -> isize {
    trace!("kernel: sys_mmap");
    TASK_MANAGER.mmap_current(start, len, prot)
}

/// Unmap anonymous memory with length `len` at `start`.
pub fn sys_munmap(start: usize, len: usize) -> isize {
    trace!("kernel: sys_munmap");
    TASK_MANAGER.munmap_current(start, len)
}
/// change data segment size
pub fn sys_sbrk(size: i32) -> isize {
    trace!("kernel: sys_sbrk");
    if let Some(old_brk) = change_program_brk(size) {
        old_brk as isize
    } else {
        -1
    }
}
