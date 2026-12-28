.intel_syntax noprefix
/* every form of the
   operands */
.globl first
.type first,@function
.section .text.first,"ax",@progbits
first:
    push rbp
    push r12
    push 5
    push qword ptr [rax + 8]
    mov rbp,rsp
    mov eax, ecx
    mov r8w, bx
    mov sil, dil
    mov ah, bl
    mov r15, [rbx+0x0]
    mov [rbx+0x10], r9d
    mov [r13], al
    mov [r12 + 1], rsp
    mov rax, [rsp]
    mov rax, [rax + 4*rcx - 200]
    mov eax, [r9*8 + 16]
    mov eax, [rbp + r10]
    mov byte ptr [rdi], 7
    mov dword ptr [rdi + r8*2 + 0x1000], -1
    mov word ptr [rdi], 300
    mov rax, -5
    mov rax, 0x123456789ab
    mov ecx, 0xffffffff
    mov r10b, 3
    mov bpl, 3
    mov rdi, offset table
2:  sub rsp, 0x1000
    test qword ptr [rsp + 8], rsp
    test al, al
    test ebx, 0x100
    test dl, 3
    cmp r11, 0x1000 # a comment
    ja 2b
    jna 3f; jmp 2b
3:  add rsp, rax
    and al, 15
    or r9b, 1
    xor eax, eax
    adc r8, [rdx]
    sbb [rdx], cx
    cmp byte ptr [rip + table], 0
    cmp dword ptr [rip + table + 4], 0x12345
    lea rcx, [rsp + 24]
    lea r10, [rip + second]
    lea rax, [rip + 2b]
    shl rax, 4
    sar ecx, 1
    shr r9, cl
    ror word ptr [rax], 3
    neg rax
    not byte ptr [rcx]
    mul r9
    imul rax, rbx
    imul eax, [rcx], 100
    imul r9, r10, 1000
    div dword ptr [rcx]
    idiv r8
    inc r8d
    dec byte ptr [rax]
    movzx eax, r9b
    movzx r9, word ptr [rax]
    movsx rax, sil
    movsxd r9, dword ptr [rsp + 4]
    cmovne rax, rbx
    setb al
    sete r9b
    bswap r9
    bswap eax
    xchg rax, [rbx]
    lock xadd [rdx], ecx
    lock cmpxchg [rdx], r8
    popcnt rax, rbx
    tzcnt r9d, eax
    bsr rax, rcx
    bt rax, 40
    crc32 eax, dl
    crc32 eax, dx
    crc32 eax, edx
    crc32 rax, rdx
    rep movsb
    rep movsb [rdi], [rsi]
    rep stosb [rdi], al
    rep movsq
    rep stosq
    std
    cld
    cpuid
    rdtsc
    xgetbv
    call second
    call rax
    call [r9 + 8]
    jmp r11
    leave
    ret
.size first, .-first
.section .text.second,"ax",@progbits
second:
    .cfi_startproc
    andps xmm0, xmm1
    andnps xmm1, xmm4
    orps xmm2, xmm7
    addps xmm3, xmm10
    mulps xmm4, xmm13
    subps xmm5, xmm0
    minps xmm6, xmm3
    divps xmm7, xmm6
    maxps xmm8, xmm9
    andpd xmm9, xmm12
    andnpd xmm10, xmm15
    orpd xmm0, xmm2
    xorpd xmm1, xmm5
    addpd xmm2, xmm8
    mulpd xmm3, xmm11
    subpd xmm4, xmm14
    divpd xmm5, xmm1
    punpcklbw xmm6, xmm4
    punpcklwd xmm7, xmm7
    punpckldq xmm8, xmm10
    pcmpgtb xmm9, xmm13
    pcmpgtw xmm10, xmm0
    pcmpgtd xmm0, xmm3
    punpckhbw xmm1, xmm6
    punpckhwd xmm2, xmm9
    punpckhdq xmm3, xmm12
    punpcklqdq xmm4, xmm15
    punpckhqdq xmm5, xmm2
    pcmpeqb xmm6, xmm5
    pcmpeqw xmm7, xmm8
    pcmpeqd xmm8, xmm11
    paddq xmm9, xmm14
    pmovmskb eax, xmm1
    pminub xmm0, xmm4
    pand xmm1, xmm7
    pmaxub xmm2, xmm10
    pandn xmm3, xmm13
    por xmm4, xmm0
    pmuludq xmm5, xmm3
    psadbw xmm6, xmm6
    psubb xmm7, xmm9
    psubw xmm8, xmm12
    psubd xmm9, xmm15
    psubq xmm10, xmm2
    paddb xmm0, xmm5
    paddw xmm1, xmm8
    paddd xmm2, xmm11
    pand xmm1, xmmword ptr [rax + 8]
    addpd xmm9, xmmword ptr [r9]
    vmovdqa xmm9, xmmword ptr [r10]
    vmovdqa xmmword ptr [rdi], xmm3
    vmovdqu ymm1, ymmword ptr [rax + 32]
    vmovaps ymm12, ymm2
    vmovapd xmm2, xmm3
    vmovupd [rax], ymm8
    lock cmpxchg16b xmmword ptr [rsi]
    lock cmpxchg8b qword ptr [r9 + 8]
    movups xmm3, [rbx+0x20]
    movups [rbx+0x20], xmm12
    vmovups ymm3, [rbx+0x20]
    vmovups [r9+0x20], ymm12
    movdqa xmm0, [rax]
    movdqu [rax + r9], xmm8
    movaps xmm9, xmm10
    movss xmm1, dword ptr [rcx]
    movsd [rcx], xmm1
    movq xmm1, rax
    movq rdx, xmm9
    movd eax, xmm2
    sqrtss xmm1, xmm1
    sqrtsd xmm8, xmm2
    cvtps2dq xmm0, xmm0
    aesimc xmm0, xmm0
    aesenc xmm0, xmm1
    aesenclast xmm0, xmm9
    aesdec xmm0, xmm1
    aesdeclast xmm0, xmm1
    aeskeygenassist xmm0, xmm1, 7
    pclmulqdq xmm0, xmm1, 16
    sha1msg1 xmm1, xmm2
    sha1msg2 xmm1, xmm2
    sha1nexte xmm1, xmm2
    sha1rnds4 xmm1, xmm2, 3
    sha256rnds2 xmm1, xmm2
    sha256msg1 xmm1, xmm2
    sha256msg2 xmm1, xmm2
    vfmadd213sd xmm1, xmm2, xmm3
    vfmadd213sd xmm9, xmm10, xmm11
    vfmadd213ss xmm1, xmm2, xmm12
    vfmaddsd xmm1, xmm1, xmm2, xmm3
    vfmaddss xmm9, xmm9, xmm10, xmm11
    stmxcsr [rsp + 0x88]
    fnstcw [rsp + 0x90]
    ldmxcsr [rdi + 0x88]
    fldcw [rdi + 0x90]
    ud2
    .cfi_endproc
.data
.p2align 4
table:
    .byte 1, 0x22, -1
    .align 4
    .long 7
    .quad first, second + 8, 0x1122334455667788
    .asciz "one, two; three # four"
.att_syntax
    lock xadd %rax, (%rcx)
    btl %esi, (%rdi)
    btsl $5, 8(%rdi,%rcx,4)
    btrq %rdx, %rax
    btcw $3, (%r9)
    btl %r8d, %eax
    movl $7, -4(%rbp)
    movq %rsp, %rbp
    movabsq $0x1122334455667788, %r10
    mov 16(%rsp), %r11
    addq $1000, %rsp
    subb $1, (%rax)
    shll $3, %ecx
    shrq %rdx
    incl 4(%rax)
    leaq name(%rip), %rdi
    callq name
    jmp *%rax
    call *8(%rax)
    jne 1f
1:  pushq %r12
    popq %r12
    setc %al
    cmpq $0, name(%rip)
