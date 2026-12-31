/* Validation-only CPU1 backing store; linked immediately after one implementation object. */
#define TB_SIZE 0x1280UL
unsigned char timer_cpu1_padding[TB_SIZE]
    __attribute__((section(".data..percpu"), aligned(64), used));
