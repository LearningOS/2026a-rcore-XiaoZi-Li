# lab3 实验报告

## 功能总结

本次实验把 get_time、mmap、munmap 迁移到 ch5 的进程结构上，并实现了 spawn 与 set_priority。spawn 按名字从内嵌应用中找到 ELF，新建拥有独立地址空间的子进程，挂到父进程的 children 链表后加入调度队列；set_priority 校验优先级不小于 2 后写入当前任务。调度器改为 stride：每个任务记录 priority 和 stride，每次取 stride 最小的任务运行，并按 BigStride/priority 累加 stride，使各进程得到的运行时间与优先级成正比。

## 问答题

### 1. stride 的 8 位溢出

不会轮到 p1。p2 的 stride 是 250，比 p1 的 255 小，所以 p2 先运行。运行一个时间片后 p2.stride = 250 + 10 = 260，用 8 位无符号数只能存成 260 mod 256 = 4。下一次比较时 p1 = 255、p2 = 4，最小的仍然是 p2，所以 p2 会连续运行。溢出把“已经领先”的 p2 变成了“刚起步”的 4，破坏了 stride 的单调顺序，这就是 8 位存储的问题。

### 2. 为什么 STRIDE_MAX - STRIDE_MIN <= BigStride / 2

设调度前最小、最大 stride 分别为 Smin、Smax，且 Smax - Smin <= B/2。被选中的任务 stride 为 Smin，它的 pass = B/prio <= B/2（因为 prio >= 2）。

- 若 Smin + pass <= Smax，调度后最大值仍是 Smax，最小值不小于 Smin，差值不超过原来的 Smax - Smin <= B/2。
- 若 Smin + pass > Smax，它成为新的最大值，而最小值仍然不小于 Smin（只有它自己被修改），差值不超过 pass <= B/2。

初始时所有 stride 都为 0，归纳可知任何时刻 Smax - Smin <= B/2。优先级 >= 2 正好保证 pass <= B/2，所以这个结论成立。

### 3. 考虑溢出的 Stride 比较器

思路是把两个 stride 的差按同宽度的有符号数解释：差为正说明 self 在“环绕后”更大，差为负说明 self 更小。这样可以把刚环绕到小数值的 stride 看成“刚刚超过最大值”。

```rust
use core::cmp::Ordering;

struct Stride(u64);

impl PartialOrd for Stride {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        let diff = self.0.wrapping_sub(other.0) as i64;
        if diff > 0 {
            Some(Ordering::Greater)
        } else if diff < 0 {
            Some(Ordering::Less)
        } else {
            None
        }
    }
}

impl PartialEq for Stride {
    fn eq(&self, _other: &Self) -> bool {
        false
    }
}
```

用题目里的 8 位例子验证：125.wrapping_sub(255) 按 i8 解释是 126 > 0，所以 125 被视为大于 255，`125 < 255` 为 false；129.wrapping_sub(255) 按 i8 解释是 -126 < 0，所以 129 被视为小于 255，`129 < 255` 为 true。与题目提示一致。前提是任意两个 stride 的真实差距远小于 2^63，本题的 BigStride 满足这一点。

## honor code

1. 在完成本次实验的过程（含此前学习的过程）中，我曾分别与 **以下各位** 就（与本次实验相关的）以下方面做过交流，还在代码中对应的位置以注释形式记录了具体的交流对象及内容：

   *无。本次实验未与同学或助教就实验内容进行讨论。*

2. 此外，我也参考了 **以下资料**，还在代码中对应的位置以注释形式记录了具体的参考来源及内容：

   *rCore-Tutorial-Guide、RISC-V 特权级规范、Rust 官方文档；使用 Trae 内置的 DeepSeek-V4.1-Flash 模型辅助讲解 spawn、stride 调度与页表相关代码，辅助完成代码实现、编译错误排查和报告文字整理。*

3. 我在模型的讲解下理解了本次实验的实现思路，并检查了最终代码；除以上方面之外的工作由我完成。
我清楚地知道，从以上方面获得的信息在一定程度上降低了实验难度，可能会影响起评分。

4. 我从未使用过他人的代码，不管是原封不动地复制，还是经过了某些等价转换。
我未曾也不会向他人（含此后各届同学）复制或公开我的实验代码，我有义务妥善保管好它们。
我提交至本实验的评测系统的代码，均无意于破坏或妨碍任何计算机系统的正常运转。
我清楚地知道，以上情况均为课程纪律所禁止，若违反，对应的实验成绩将按“-100”分计。
