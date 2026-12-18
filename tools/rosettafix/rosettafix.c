// rosettafix.dll - lets x86 code with junk REP/REPNE prefixes run under Rosetta 2.
//
// Real x86 CPUs ignore F2/F3 in front of non-string instructions (e.g. `repne lea`);
// Rosetta 2 raises an illegal-instruction fault instead. Copy protectors fill their
// loaders with such junk. A vectored exception handler catches the fault, copies the
// instruction without the F2/F3 bytes into a trampoline followed by a jump back to the
// next instruction, and resumes there. The original code bytes are never modified,
// so self-checksumming / code-as-key decryption keeps working.
#include <windows.h>
#include <stdio.h>

static char g_log[MAX_PATH];
static LONG g_fixed, g_other;
static BYTE *g_tramp;
static LONG g_tramp_used;
#define TRAMP_SIZE (1 << 20)
#define CACHE_BITS 14
static struct { DWORD ip; BYTE *t; BYTE orig[16]; } g_cache[1 << CACHE_BITS];
static CRITICAL_SECTION g_lock;

static void logf(const char *fmt, DWORD a, DWORD b, DWORD c) {
    if (!g_log[0]) return;
    FILE *f = fopen(g_log, "a");
    if (!f) return;
    fprintf(f, fmt, a, b, c);
    fclose(f);
}

static int is_prefix(BYTE b) {
    return b == 0xF2 || b == 0xF3 || b == 0x26 || b == 0x2E || b == 0x36 ||
           b == 0x3E || b == 0x64 || b == 0x65 || b == 0x66 || b == 0x67 || b == 0xF0;
}

static int rep_meaningful(BYTE op) {
    return (op >= 0xA4 && op <= 0xA7) || (op >= 0xAA && op <= 0xAF) ||
           (op >= 0x6C && op <= 0x6F) || op == 0x90 || op == 0x0F;
}

// length of a ModRM operand (modrm byte + sib + displacement)
static int modrm_len(const BYTE *p, int addr16) {
    BYTE m = p[0], mod = m >> 6, rm = m & 7;
    if (mod == 3) return 1;
    if (addr16) {
        if (mod == 0 && rm == 6) return 3;
        return 1 + (mod == 1 ? 1 : mod == 2 ? 2 : 0);
    }
    int n = 1;
    if (rm == 4) {
        BYTE sib = p[1];
        n++;
        if (mod == 0 && (sib & 7) == 5) return n + 4;
    } else if (mod == 0 && rm == 5) {
        return n + 4;
    }
    return n + (mod == 1 ? 1 : mod == 2 ? 4 : 0);
}

// length of the opcode+operands part (after prefixes); 0 = unknown / not relocatable
static int body_len(const BYTE *p, int op16, int addr16) {
    BYTE o = p[0];
    int iz = op16 ? 2 : 4;
    if (o < 0x40 && (o & 7) <= 3 && o != 0x0F) return 1 + modrm_len(p + 1, addr16);
    if (o < 0x40 && (o & 7) == 4) return 2;
    if (o < 0x40 && (o & 7) == 5) return 1 + iz;
    if (o < 0x40) return 1;                         // push/pop seg, daa, aaa...
    if (o >= 0x40 && o <= 0x61) return 1;           // inc/dec/push/pop/pushad/popad
    switch (o) {
    case 0x62: case 0x63: case 0x84: case 0x85: case 0x86: case 0x87: case 0x88:
    case 0x89: case 0x8A: case 0x8B: case 0x8C: case 0x8D: case 0x8E: case 0x8F:
    case 0xC4: case 0xC5: case 0xD0: case 0xD1: case 0xD2: case 0xD3: case 0xFE:
        return 1 + modrm_len(p + 1, addr16);
    case 0xD8: case 0xD9: case 0xDA: case 0xDB: case 0xDC: case 0xDD: case 0xDE: case 0xDF:
        return 1 + modrm_len(p + 1, addr16);
    case 0x6B: case 0x80: case 0x82: case 0x83: case 0xC0: case 0xC1: case 0xC6:
        return 1 + modrm_len(p + 1, addr16) + 1;
    case 0x69: case 0x81: case 0xC7:
        return 1 + modrm_len(p + 1, addr16) + iz;
    case 0xF6: return 1 + modrm_len(p + 1, addr16) + (((p[1] >> 3) & 7) < 2 ? 1 : 0);
    case 0xF7: return 1 + modrm_len(p + 1, addr16) + (((p[1] >> 3) & 7) < 2 ? iz : 0);
    case 0xFF: {
        int r = (p[1] >> 3) & 7;
        if (r >= 2 && r <= 5) return 0;             // call/jmp indirect: leave alone
        return 1 + modrm_len(p + 1, addr16);
    }
    case 0x68: return 1 + iz;
    case 0x6A: case 0xA8: case 0xCD: case 0xD4: case 0xD5:
    case 0xE4: case 0xE5: case 0xE6: case 0xE7: return 2;
    case 0xA9: return 1 + iz;
    case 0xA0: case 0xA1: case 0xA2: case 0xA3: return 1 + (addr16 ? 2 : 4);
    case 0xC2: case 0xCA: return 3;
    case 0xC8: return 4;
    case 0x9A: case 0xEA: return 0;                 // far call/jmp
    }
    if (o >= 0xB0 && o <= 0xB7) return 2;
    if (o >= 0xB8 && o <= 0xBF) return 1 + iz;
    if ((o >= 0x70 && o <= 0x7F) || (o >= 0xE0 && o <= 0xE3) || o == 0xE8 || o == 0xE9 || o == 0xEB)
        return 0;                                   // relative branches: not relocatable
    return 1;                                       // remaining single-byte opcodes
}

static BYTE *make_trampoline(BYTE *ip) {
    int n = 0, reps = 0, op16 = 0, addr16 = 0;
    while (n < 14 && is_prefix(ip[n])) {
        if (ip[n] == 0xF2 || ip[n] == 0xF3) reps++;
        if (ip[n] == 0x66) op16 = 1;
        if (ip[n] == 0x67) addr16 = 1;
        n++;
    }
    if (!reps || rep_meaningful(ip[n])) return NULL;
    int body = body_len(ip + n, op16, addr16);
    if (!body) return NULL;
    int total = n + body;
    LONG need = total + 5 + 3;
    LONG at = InterlockedExchangeAdd(&g_tramp_used, need);
    if (at + need > TRAMP_SIZE) return NULL;
    BYTE *t = g_tramp + at, *w = t;
    DWORD old;
    // flip protection so Rosetta drops any translation of this page before we write
    VirtualProtect(t, need, PAGE_READWRITE, &old);
    for (int i = 0; i < n; i++) if (ip[i] != 0xF2 && ip[i] != 0xF3) *w++ = ip[i];
    for (int i = 0; i < body; i++) *w++ = ip[n + i];
    *w++ = 0xE9;
    *(LONG *)w = (LONG)((ip + total) - (w + 4));
    VirtualProtect(t, need, PAGE_EXECUTE_READ, &old);
    FlushInstructionCache(GetCurrentProcess(), t, need);
    return t;
}

static LONG CALLBACK handler(EXCEPTION_POINTERS *ep) {
    DWORD code = ep->ExceptionRecord->ExceptionCode;
    DWORD eip = ep->ContextRecord->Eip;
    if (code != EXCEPTION_ILLEGAL_INSTRUCTION) {
        LONG c = InterlockedIncrement(&g_other);
        if (c <= 40) logf("exception %08lx at %08lx (info %08lx)\n", code, eip,
                          ep->ExceptionRecord->NumberParameters > 1 ? ep->ExceptionRecord->ExceptionInformation[1] : 0);
        return EXCEPTION_CONTINUE_SEARCH;
    }
    BYTE *ip = (BYTE *)eip;
    if (IsBadReadPtr(ip, 16)) return EXCEPTION_CONTINUE_SEARCH;
    unsigned h = (eip * 2654435761u) >> (32 - CACHE_BITS);
    BYTE *t = NULL;
    EnterCriticalSection(&g_lock);
    // reuse a trampoline only if the code there is still the same (it may be re-decrypted)
    if (g_cache[h].ip == eip && memcmp(g_cache[h].orig, ip, 16) == 0) t = g_cache[h].t;
    if (!t) {
        t = make_trampoline(ip);
        if (t) { g_cache[h].ip = eip; g_cache[h].t = t; memcpy(g_cache[h].orig, ip, 16); }
    }
    LeaveCriticalSection(&g_lock);
    if (!t) {
        logf("cannot handle illegal instruction at %08lx: %08lx %08lx\n", eip,
             *(DWORD *)ip, *(DWORD *)(ip + 4));
        return EXCEPTION_CONTINUE_SEARCH;
    }
    LONG c = InterlockedIncrement(&g_fixed);
    if (c <= 10 || (c % 1000) == 0) logf("trampolined #%lu at %08lx%c\n", (DWORD)c, eip, ' ');
    ep->ContextRecord->Eip = (DWORD)t;
    return EXCEPTION_CONTINUE_EXECUTION;
}

__declspec(dllexport) void RosettaFixDummy(void) {}

BOOL WINAPI DllMain(HINSTANCE inst, DWORD reason, LPVOID reserved) {
    if (reason == DLL_PROCESS_ATTACH) {
        DWORD len = GetEnvironmentVariableA("ROSETTAFIX_LOG", g_log, sizeof g_log);
        if (len == 0 || len >= sizeof g_log) g_log[0] = 0;
        InitializeCriticalSection(&g_lock);
        g_tramp = VirtualAlloc(NULL, TRAMP_SIZE, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
        AddVectoredExceptionHandler(1, handler);
        logf("rosettafix (trampoline) loaded, pid %lu, tramp %08lx%c\n", GetCurrentProcessId(), (DWORD)g_tramp, ' ');
    }
    return TRUE;
}
