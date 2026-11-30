use crate::sync::{Condvar, Mutex, MutexBlocking, MutexSpin, Semaphore};
use crate::task::{
    block_current_and_run_next, current_process, current_task, ProcessControlBlock,
};
use crate::timer::{add_timer, get_time_ms};
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
/// sleep syscall
pub fn sys_sleep(ms: usize) -> isize {
    trace!(
        "kernel:pid[{}] tid[{}] sys_sleep",
        current_task().unwrap().process.upgrade().unwrap().getpid(),
        current_task()
            .unwrap()
            .inner_exclusive_access()
            .res
            .as_ref()
            .unwrap()
            .tid
    );
    let expire_ms = get_time_ms() + ms;
    let task = current_task().unwrap();
    add_timer(expire_ms, task);
    block_current_and_run_next();
    0
}
/// mutex create syscall
pub fn sys_mutex_create(blocking: bool) -> isize {
    trace!(
        "kernel:pid[{}] tid[{}] sys_mutex_create",
        current_task().unwrap().process.upgrade().unwrap().getpid(),
        current_task()
            .unwrap()
            .inner_exclusive_access()
            .res
            .as_ref()
            .unwrap()
            .tid
    );
    let process = current_process();
    let mutex: Option<Arc<dyn Mutex>> = if !blocking {
        Some(Arc::new(MutexSpin::new()))
    } else {
        Some(Arc::new(MutexBlocking::new()))
    };
    let mut process_inner = process.inner_exclusive_access();
    if let Some(id) = process_inner
        .mutex_list
        .iter()
        .enumerate()
        .find(|(_, item)| item.is_none())
        .map(|(id, _)| id)
    {
        process_inner.mutex_list[id] = mutex;
        id as isize
    } else {
        process_inner.mutex_list.push(mutex);
        process_inner.mutex_list.len() as isize - 1
    }
}
/// mutex lock syscall
pub fn sys_mutex_lock(mutex_id: usize) -> isize {
    trace!(
        "kernel:pid[{}] tid[{}] sys_mutex_lock",
        current_task().unwrap().process.upgrade().unwrap().getpid(),
        current_task()
            .unwrap()
            .inner_exclusive_access()
            .res
            .as_ref()
            .unwrap()
            .tid
    );
    let process = current_process();
    let mutex = {
        let process_inner = process.inner_exclusive_access();
        Arc::clone(process_inner.mutex_list[mutex_id].as_ref().unwrap())
    };
    let detect = process.inner_exclusive_access().deadlock_detect;
    let task = current_task().unwrap();
    if detect {
        task.inner_exclusive_access().pending_mutex = Some(mutex_id);
        if !mutex_is_safe(&process) {
            task.inner_exclusive_access().pending_mutex = None;
            return -0xDEAD;
        }
    }
    mutex.lock();
    let mut task_inner = task.inner_exclusive_access();
    task_inner.pending_mutex = None;
    task_inner.held_mutexes.push(mutex_id);
    0
}
/// mutex unlock syscall
pub fn sys_mutex_unlock(mutex_id: usize) -> isize {
    trace!(
        "kernel:pid[{}] tid[{}] sys_mutex_unlock",
        current_task().unwrap().process.upgrade().unwrap().getpid(),
        current_task()
            .unwrap()
            .inner_exclusive_access()
            .res
            .as_ref()
            .unwrap()
            .tid
    );
    let process = current_process();
    let mutex = {
        let process_inner = process.inner_exclusive_access();
        Arc::clone(process_inner.mutex_list[mutex_id].as_ref().unwrap())
    };
    let task = current_task().unwrap();
    {
        let mut task_inner = task.inner_exclusive_access();
        if let Some(pos) = task_inner
            .held_mutexes
            .iter()
            .rposition(|&mid| mid == mutex_id)
        {
            task_inner.held_mutexes.remove(pos);
        }
    }
    mutex.unlock();
    0
}
/// semaphore create syscall
pub fn sys_semaphore_create(res_count: usize) -> isize {
    trace!(
        "kernel:pid[{}] tid[{}] sys_semaphore_create",
        current_task().unwrap().process.upgrade().unwrap().getpid(),
        current_task()
            .unwrap()
            .inner_exclusive_access()
            .res
            .as_ref()
            .unwrap()
            .tid
    );
    let process = current_process();
    let mut process_inner = process.inner_exclusive_access();
    let id = if let Some(id) = process_inner
        .semaphore_list
        .iter()
        .enumerate()
        .find(|(_, item)| item.is_none())
        .map(|(id, _)| id)
    {
        process_inner.semaphore_list[id] = Some(Arc::new(Semaphore::new(res_count)));
        process_inner.semaphore_capacity[id] = res_count;
        id
    } else {
        process_inner
            .semaphore_list
            .push(Some(Arc::new(Semaphore::new(res_count))));
        process_inner.semaphore_capacity.push(res_count);
        process_inner.semaphore_list.len() - 1
    };
    id as isize
}
/// semaphore up syscall
pub fn sys_semaphore_up(sem_id: usize) -> isize {
    trace!(
        "kernel:pid[{}] tid[{}] sys_semaphore_up",
        current_task().unwrap().process.upgrade().unwrap().getpid(),
        current_task()
            .unwrap()
            .inner_exclusive_access()
            .res
            .as_ref()
            .unwrap()
            .tid
    );
    let process = current_process();
    let sem = {
        let process_inner = process.inner_exclusive_access();
        Arc::clone(process_inner.semaphore_list[sem_id].as_ref().unwrap())
    };
    let task = current_task().unwrap();
    {
        let mut task_inner = task.inner_exclusive_access();
        if let Some(pos) = task_inner
            .held_semaphores
            .iter()
            .rposition(|&sid| sid == sem_id)
        {
            task_inner.held_semaphores.remove(pos);
        }
    }
    sem.up();
    0
}
/// semaphore down syscall
pub fn sys_semaphore_down(sem_id: usize) -> isize {
    trace!(
        "kernel:pid[{}] tid[{}] sys_semaphore_down",
        current_task().unwrap().process.upgrade().unwrap().getpid(),
        current_task()
            .unwrap()
            .inner_exclusive_access()
            .res
            .as_ref()
            .unwrap()
            .tid
    );
    let process = current_process();
    let sem = {
        let process_inner = process.inner_exclusive_access();
        Arc::clone(process_inner.semaphore_list[sem_id].as_ref().unwrap())
    };
    let detect = process.inner_exclusive_access().deadlock_detect;
    let task = current_task().unwrap();
    if detect {
        task.inner_exclusive_access().pending_semaphore = Some(sem_id);
        if !semaphore_is_safe(&process) {
            task.inner_exclusive_access().pending_semaphore = None;
            return -0xDEAD;
        }
    }
    sem.down();
    let mut task_inner = task.inner_exclusive_access();
    task_inner.pending_semaphore = None;
    task_inner.held_semaphores.push(sem_id);
    0
}
/// condvar create syscall
pub fn sys_condvar_create() -> isize {
    trace!(
        "kernel:pid[{}] tid[{}] sys_condvar_create",
        current_task().unwrap().process.upgrade().unwrap().getpid(),
        current_task()
            .unwrap()
            .inner_exclusive_access()
            .res
            .as_ref()
            .unwrap()
            .tid
    );
    let process = current_process();
    let mut process_inner = process.inner_exclusive_access();
    let id = if let Some(id) = process_inner
        .condvar_list
        .iter()
        .enumerate()
        .find(|(_, item)| item.is_none())
        .map(|(id, _)| id)
    {
        process_inner.condvar_list[id] = Some(Arc::new(Condvar::new()));
        id
    } else {
        process_inner
            .condvar_list
            .push(Some(Arc::new(Condvar::new())));
        process_inner.condvar_list.len() - 1
    };
    id as isize
}
/// condvar signal syscall
pub fn sys_condvar_signal(condvar_id: usize) -> isize {
    trace!(
        "kernel:pid[{}] tid[{}] sys_condvar_signal",
        current_task().unwrap().process.upgrade().unwrap().getpid(),
        current_task()
            .unwrap()
            .inner_exclusive_access()
            .res
            .as_ref()
            .unwrap()
            .tid
    );
    let process = current_process();
    let process_inner = process.inner_exclusive_access();
    let condvar = Arc::clone(process_inner.condvar_list[condvar_id].as_ref().unwrap());
    drop(process_inner);
    condvar.signal();
    0
}
/// condvar wait syscall
pub fn sys_condvar_wait(condvar_id: usize, mutex_id: usize) -> isize {
    trace!(
        "kernel:pid[{}] tid[{}] sys_condvar_wait",
        current_task().unwrap().process.upgrade().unwrap().getpid(),
        current_task()
            .unwrap()
            .inner_exclusive_access()
            .res
            .as_ref()
            .unwrap()
            .tid
    );
    let process = current_process();
    let process_inner = process.inner_exclusive_access();
    let condvar = Arc::clone(process_inner.condvar_list[condvar_id].as_ref().unwrap());
    let mutex = Arc::clone(process_inner.mutex_list[mutex_id].as_ref().unwrap());
    drop(process_inner);
    condvar.wait(mutex);
    0
}
/// enable or disable deadlock detection for the current process
pub fn sys_enable_deadlock_detect(enabled: usize) -> isize {
    if enabled > 1 {
        return -1;
    }
    current_process().inner_exclusive_access().deadlock_detect = enabled == 1;
    0
}

fn is_safe(alloc: &[Vec<usize>], need: &[Vec<usize>], available: &[usize]) -> bool {
    let task_count = alloc.len();
    let resource_count = available.len();
    let mut work = available.to_vec();
    let mut finish = vec![false; task_count];
    let mut changed = true;
    while changed {
        changed = false;
        for i in 0..task_count {
            if !finish[i] && (0..resource_count).all(|j| need[i][j] <= work[j]) {
                for j in 0..resource_count {
                    work[j] += alloc[i][j];
                }
                finish[i] = true;
                changed = true;
            }
        }
    }
    finish.iter().all(|&done| done)
}

fn mutex_is_safe(process: &Arc<ProcessControlBlock>) -> bool {
    let process_inner = process.inner_exclusive_access();
    let task_count = process_inner.tasks.len();
    let resource_count = process_inner.mutex_list.len();
    let mut alloc = vec![vec![0usize; resource_count]; task_count];
    let mut need = vec![vec![0usize; resource_count]; task_count];
    for (i, task) in process_inner.tasks.iter().enumerate() {
        if let Some(task) = task {
            let task_inner = task.inner_exclusive_access();
            for &mid in task_inner.held_mutexes.iter() {
                alloc[i][mid] += 1;
            }
            if let Some(mid) = task_inner.pending_mutex {
                need[i][mid] = 1;
            }
        }
    }
    let mut available = vec![1usize; resource_count];
    for j in 0..resource_count {
        for i in 0..task_count {
            if alloc[i][j] > 0 {
                available[j] = 0;
            }
        }
    }
    is_safe(&alloc, &need, &available)
}

fn semaphore_is_safe(process: &Arc<ProcessControlBlock>) -> bool {
    let process_inner = process.inner_exclusive_access();
    let task_count = process_inner.tasks.len();
    let resource_count = process_inner.semaphore_list.len();
    let mut alloc = vec![vec![0usize; resource_count]; task_count];
    let mut need = vec![vec![0usize; resource_count]; task_count];
    for (i, task) in process_inner.tasks.iter().enumerate() {
        if let Some(task) = task {
            let task_inner = task.inner_exclusive_access();
            for &sid in task_inner.held_semaphores.iter() {
                alloc[i][sid] += 1;
            }
            if let Some(sid) = task_inner.pending_semaphore {
                need[i][sid] = 1;
            }
        }
    }
    let mut available = vec![0usize; resource_count];
    for j in 0..resource_count {
        let mut used = 0;
        for i in 0..task_count {
            used += alloc[i][j];
        }
        let capacity = *process_inner.semaphore_capacity.get(j).unwrap_or(&0);
        available[j] = capacity.saturating_sub(used);
    }
    is_safe(&alloc, &need, &available)
}
