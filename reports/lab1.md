# lab1 实验报告

## 功能总结

本次实验给任务增加了按系统调用编号索引的计数数组，可以在系统调用统一入口、分发之前累加当前任务的调用次数。在此基础上实现了sys_trace的三种功能：读取用户指定地址的一个字节、向该地址写入一个字节，以及查询当前任务对某个系统调用的调用次数。

## 问答题

### 1. U 态违规行为观察

本次实验使用的 SBI 是 RustSBI 0.4.1。

运行 ch2b_bad_address 时，内核打印 `PageFault ... bad addr = 0x0`，原因是 机器内存从0x80000000开始，地址0不在可访问的物理内存范围内，所以写数据会触发存储访问异常，内核打印PageFault并杀掉任务。

运行 ch2b_bad_instructions 时，内核打印 `IllegalInstruction`，原因是 sret是从S态返回的特权指令，只有S态和M态能执行，U态执行是非法的，CPU报非法指令异常，内核打印IllegalInstruction in application, kernel killed it.。

运行 ch2b_bad_register 时，内核打印 `IllegalInstruction`，原因是 在U态执行 csrr {}, sstatus，想读S态的sstatus寄存器，U态没有权限访问S态CSR，同样触发非法指令异常，输出和第二个一样。

### 2. trap.S 分析

#### 2.1

sp 指向内核栈上那块TrapContext的起始地址；第一种情景是处理完一次系统调用或异常后，trap_handler 返回，代码从__alltraps顺序落入__restore，此时sp还是那块TrapContext；第二种情景是任务第一次被调度，TaskContext::goto_restore把ra设成__restore、sp设成预置的TrapContext，__switch一恢复就直接跳过来。

#### 2.2

"ld t0, 32*8(sp)"取的是sstatus，"ld t1, 33*8(sp)"取的是sepc，"ld t2, 2*8(sp)"取的是用户栈指针，然后三条csrw把这三个值写回对应的CSR。
sstatus里有一位 SPP，决定sret之后回到S态还是U态，还有SPIE决定回去后中断开不开；sepc是用户程序下一条要执行的指令地址，sret会跳到这里；sscratch存用户栈指针，下次从 U 态陷入内核时，__alltraps第一条csrrw才能把用户栈和内核栈换过来。这三个不恢复，sret就回不到正确的位置和特权级。

#### 2.3

x2是sp，它正是用来寻址这块TrapContext的基址，如果循环里提前把用户栈指针恢复到sp，后面的ld就找不到TrapContext了。所以sp需要留到最后，先用ld t2，2*8(sp)把用户栈指针取到t2，再通过L60的csrrw和sscratch交换回来。x4是tp，线程指针，这个系统里的用户程序不用它，注释写的是“application does not use it”，所以既不保存也不恢复。

#### 2.4

执行指令之后，sp和sscratch交换，sp变成用户栈指针，sscratch变成内核栈顶，这样紧接着的sret就用用户栈返回用户态，也为下一次陷入内核做好准备，L13 再交换时sp又能变回内核栈顶。

#### 2.5

状态切换发生在sret指令。sret是从S态返回的特权指令，硬件会把pc设成sepc，把当前特权级设成sstatus.SPP记录的那个级别，再按sstatus.SPIE恢复中断使能。因为这次 trap 是从U态进来的，保存下来的SPP就是U，所以sret一执行，CPU就回到U态，从sepc指向的用户指令继续跑。前面 L43 到 L48 恢复sstatus和sepc，就是为这条指令做准备。

#### 2.6

执行指令之后，sp和sscratch交换，sscratch变成用户栈指针，sp变成内核栈顶，这样内核才有自己的栈可以压 TrapContext。

#### 2.7

切换点是用户程序里的ecall指令。用户程序执行ecall的那一刻，硬件检测到“来自 U 态的环境调用”，把特权级切成 S，把当前pc存进sepc，然后跳到stvec指向的__alltraps。

## honor code

1. 在完成本次实验的过程（含此前学习的过程）中，我曾分别与 **以下各位** 就（与本次实验相关的）以下方面做过交流，还在代码中对应的位置以注释形式记录了具体的交流对象及内容：

   *无。本次实验未与同学或助教就实验内容进行讨论。*

2. 此外，我也参考了 **以下资料**，还在代码中对应的位置以注释形式记录了具体的参考来源及内容：

   *rCore-Tutorial-Guide、Rust 官方文档、RustSBI 文档；使用 Trae 内置的 DeepSeek-V4.1-Flash 模型，在本次对话中辅助理解 trap 流程、排查编译错误和修改文字表述。*

3. 我独立完成了本次实验除以上方面之外的所有工作，包括代码与文档。
我清楚地知道，从以上方面获得的信息在一定程度上降低了实验难度，可能会影响起评分。

4. 我从未使用过他人的代码，不管是原封不动地复制，还是经过了某些等价转换。
我未曾也不会向他人（含此后各届同学）复制或公开我的实验代码，我有义务妥善保管好它们。
我提交至本实验的评测系统的代码，均无意于破坏或妨碍任何计算机系统的正常运转。
我清楚地知道，以上情况均为本课程纪律所禁止，若违反，对应的实验成绩将按“-100”分计。