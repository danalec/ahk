/* The helper: a freestanding Windows program run by raven or Wine.
 *
 * The tree's DllCall calls a function of a library of the machine. On a Linux
 * box, native `.so` calls go through `native.rs`, while Windows DLL calls are
 * forwarded here over stdin/stdout, one tab-separated line per request:
 *
 *   call:       library \t function \t return-type \t count \t type \t value ...
 *   answer:     ok \t value \t block ...      or      error \t reason
 *
 * Control commands (prefixed with `@`, never colliding with DLL names):
 *   @load  \t library                 -> ok \t 0000000000000001 \t
 *   @read  \t addr_hex \t len_dec     -> ok \t hexbytes \t
 *   @write \t addr_hex \t hexbytes    -> ok \t 0000000000000001 \t
 *   @lasterror                        -> ok \t hex(last_error) \t
 */

typedef unsigned int u32;
typedef unsigned long long u64;
typedef unsigned short u16;
typedef int BOOL;

typedef void *HANDLE;
typedef void *HMODULE;
typedef void *FARPROC;

#if defined(__x86_64__)
typedef unsigned long long usize_t;
#define POINTER_WIDTH 8
#else
typedef unsigned int usize_t;
#define POINTER_WIDTH 4
#endif

#define STD_INPUT_HANDLE ((u32) - 10)
#define STD_OUTPUT_HANDLE ((u32) - 11)
#define MEM_COMMIT 0x1000
#define MEM_RESERVE 0x2000
#define MEM_RELEASE 0x8000
#define PAGE_READWRITE 0x04

__declspec(dllimport) HMODULE __stdcall LoadLibraryW(const u16 *path);
__declspec(dllimport) FARPROC __stdcall GetProcAddress(HMODULE module, const char *name);
__declspec(dllimport) HANDLE __stdcall GetStdHandle(u32 which);
__declspec(dllimport) BOOL __stdcall ReadFile(HANDLE handle, void *buffer, u32 count,
                                             u32 *read, void *overlapped);
__declspec(dllimport) BOOL __stdcall WriteFile(HANDLE handle, const void *buffer, u32 count,
                                              u32 *written, void *overlapped);
__declspec(dllimport) void *__stdcall VirtualAlloc(void *addr, usize_t size, u32 type, u32 prot);
__declspec(dllimport) BOOL __stdcall VirtualFree(void *addr, usize_t size, u32 type);
__declspec(dllimport) u32 __stdcall GetLastError(void);
__declspec(dllimport) BOOL __stdcall IsBadReadPtr(const void *ptr, usize_t len);
__declspec(dllimport) BOOL __stdcall IsBadWritePtr(void *ptr, usize_t len);

struct kind {
    const char *name;
    int width;
    int is_float;
    int is_text;
    int is_buf;
    int character_width;
    int is_unsigned;
};

static const struct kind kinds[] = {
    {"int", 4, 0, 0, 0, 0, 0},
    {"int64", 8, 0, 0, 0, 0, 0},
    {"short", 2, 0, 0, 0, 0, 0},
    {"char", 1, 0, 0, 0, 0, 0},
    {"uchar", 1, 0, 0, 0, 0, 1},
    {"ushort", 2, 0, 0, 0, 0, 1},
    {"uint", 4, 0, 0, 0, 0, 1},
    {"uint64", 8, 0, 0, 0, 0, 1},
    {"float", 4, 1, 0, 0, 0, 0},
    {"double", 8, 1, 0, 0, 0, 0},
    {"ptr", POINTER_WIDTH, 0, 0, 0, 0, 0},
    {"uptr", POINTER_WIDTH, 0, 0, 0, 0, 1},
    {"str", 2, 0, 1, 0, 2, 0},
    {"wstr", 2, 0, 1, 0, 2, 0},
    {"astr", 1, 0, 1, 0, 1, 0},
    {"buf", POINTER_WIDTH, 0, 0, 1, 0, 1},
};

#define KINDS ((int) (sizeof(kinds) / sizeof(kinds[0])))
#define MAX_ARGUMENTS 32
#define TEXT_AREA 65536
#define BLOCK_AREA 4096
#define HEX_CHUNK 4096

static unsigned char block_area[MAX_ARGUMENTS][BLOCK_AREA];
static unsigned char answer_bytes[TEXT_AREA];
static char chunk[16384];
static char hex_out[HEX_CHUNK];
static u32 saved_last_error = 0;

/* ------------------------------------------------------------------ text */

static int text_length(const char *text)
{
    int length = 0;
    while (text[length])
        length++;
    return length;
}

static int same_text(const char *left, const char *right, int length)
{
    int at;
    for (at = 0; at < length; at++)
        if (left[at] != right[at])
            return 0;
    return 1;
}

static void write_all(HANDLE handle, const char *buf, int len)
{
    int off = 0;
    while (off < len) {
        u32 written = 0;
        if (!WriteFile(handle, buf + off, (u32) (len - off), &written, 0) || !written)
            break;
        off += (int) written;
    }
}

static void say(HANDLE handle, const char *text)
{
    write_all(handle, text, text_length(text));
}

static void say_hex(HANDLE handle, u64 number)
{
    static const char digits[] = "0123456789abcdef";
    char text[17];
    int at = 16;
    int index;
    text[16] = 0;
    for (index = 0; index < 16; index++) {
        text[--at] = digits[number & 15];
        number >>= 4;
    }
    write_all(handle, text, 16);
}

static void say_bytes(HANDLE handle, const unsigned char *bytes, int length)
{
    static const char digits[] = "0123456789abcdef";
    int pos = 0;
    int at;
    for (at = 0; at < length; at++) {
        hex_out[pos++] = digits[bytes[at] >> 4];
        hex_out[pos++] = digits[bytes[at] & 15];
        if (pos >= HEX_CHUNK - 2) {
            write_all(handle, hex_out, pos);
            pos = 0;
        }
    }
    if (pos > 0)
        write_all(handle, hex_out, pos);
}

/* ------------------------------------------------------------------ hex */

static int digit(char symbol)
{
    if (symbol >= '0' && symbol <= '9')
        return symbol - '0';
    if (symbol >= 'a' && symbol <= 'f')
        return symbol - 'a' + 10;
    if (symbol >= 'A' && symbol <= 'F')
        return symbol - 'A' + 10;
    return -1;
}

static u64 from_hex(const char *text, int length)
{
    u64 number = 0;
    int index;
    for (index = 0; index < length; index++) {
        int value = digit(text[index]);
        if (value < 0)
            break;
        number = (number << 4) | (u64) value;
    }
    return number;
}

static int from_decimal(const char *text)
{
    int number = 0;
    int at;
    for (at = 0; text[at]; at++) {
        if (text[at] < '0' || text[at] > '9')
            break;
        number = number * 10 + (text[at] - '0');
    }
    return number;
}

static void *alloc_mem(int bytes)
{
    usize_t sz = (usize_t) (bytes > 0 ? bytes : 1);
    return VirtualAlloc(0, sz, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
}

static void free_mem(void *ptr)
{
    if (ptr)
        VirtualFree(ptr, 0, MEM_RELEASE);
}

/* Retain recent buf* allocations in guest memory so self-referential Win32
   pointers inside returned structs (e.g. IP_ADAPTER_INFO.Next,
   SYSTEM_PROCESS_INFORMATION.ImageName.Buffer) remain readable via @read. */
#define BUF_POOL_SLOTS 32
static void *buf_pool_ptr[BUF_POOL_SLOTS];
static int buf_pool_head = 0;

static void retain_buf_mem(void *ptr)
{
    if (!ptr)
        return;
    if (buf_pool_ptr[buf_pool_head])
        free_mem(buf_pool_ptr[buf_pool_head]);
    buf_pool_ptr[buf_pool_head] = ptr;
    buf_pool_head = (buf_pool_head + 1) % BUF_POOL_SLOTS;
}

/* ----------------------------------------------------------------- kinds */

static const struct kind *kind_of(const char *name)
{
    int index;
    int length = text_length(name);
    for (index = 0; index < KINDS; index++)
        if (text_length(kinds[index].name) == length && same_text(kinds[index].name, name, length))
            return &kinds[index];
    return 0;
}

static u64 narrow(u64 number, const struct kind *kind)
{
    int bits = kind->width * 8;
    if (bits >= 64)
        return number;
    number &= ((u64) 1 << bits) - 1;
    if (!kind->is_unsigned && (number & ((u64) 1 << (bits - 1))))
        number |= ~(((u64) 1 << bits) - 1);
    return number;
}

/* ------------------------------------------------------------------ call */

#if defined(__x86_64__)

static u64 integer_answer;
static u64 float_answer;

static void invoke(u64 function, const u64 *words, int count)
{
    u64 gpr[4];
    u64 xmm[4];
    u64 stack[MAX_ARGUMENTS];
    int stack_size = 0;
    int index;

    for (index = 0; index < 4; index++) {
        gpr[index] = 0;
        xmm[index] = 0;
    }
    for (index = 0; index < count; index++) {
        u64 word = words[index];
        if (index < 4) {
            gpr[index] = word;
            xmm[index] = word;
        } else {
            stack[stack_size++] = word;
        }
    }

    __asm__ volatile(
        "push %%rbx\n\t"
        "mov %%rsp, %%rbx\n\t"
        "sub %[frame], %%rsp\n\t"
        "and $-16, %%rsp\n\t"
        "xor %%eax, %%eax\n\t"
        "1:\n\t"
        "cmp %[scount], %%rax\n\t"
        "jae 2f\n\t"
        "mov (%[stack],%%rax,8), %%rdx\n\t"
        "mov %%rdx, 32(%%rsp,%%rax,8)\n\t"
        "inc %%rax\n\t"
        "jmp 1b\n\t"
        "2:\n\t"
        "movq (%[xmm]), %%xmm0\n\t"
        "movq 8(%[xmm]), %%xmm1\n\t"
        "movq 16(%[xmm]), %%xmm2\n\t"
        "movq 24(%[xmm]), %%xmm3\n\t"
        "mov (%[gpr]), %%rcx\n\t"
        "mov 8(%[gpr]), %%rdx\n\t"
        "mov 16(%[gpr]), %%r8\n\t"
        "mov 24(%[gpr]), %%r9\n\t"
        "call *%[function]\n\t"
        "movq %%xmm0, %[floating]\n\t"
        "movq %%rax, %[integer]\n\t"
        "mov %%rbx, %%rsp\n\t"
        "pop %%rbx\n\t"
        : [integer] "=m"(integer_answer), [floating] "=m"(float_answer)
        : [gpr] "r"(gpr), [xmm] "r"(xmm), [stack] "r"(stack),
          [frame] "r"((u64) (48 + stack_size * 8)),
          [scount] "r"((u64) stack_size),
          [function] "r"(function)
        : "rax", "rcx", "rdx", "r8", "r9", "r10", "r11", "rbx",
          "xmm0", "xmm1", "xmm2", "xmm3", "memory", "cc");
}

#else

extern unsigned long long ahk_invoke32(void *function, const unsigned int *image, int slots);
extern unsigned long long ahk_float32(void);

static u64 integer_answer;
static u64 float_answer;

static u64 invoke(u32 function, const u32 *image, int slots)
{
    return ahk_invoke32((void *) (u32) function, image, slots);
}

static u64 take_float(void)
{
    return ahk_float32();
}

#endif

/* -------------------------------------------------------------- the call */

static void answer_error(HANDLE out, const char *reason)
{
    say(out, "error\t");
    say(out, reason);
    say(out, "\n");
}

static HMODULE load_dll(const char *library)
{
    u16 wide[512];
    int at;
    for (at = 0; at < 511 && library[at]; at++)
        wide[at] = (u16) (unsigned char) library[at];
    wide[at] = 0;
    return LoadLibraryW(wide);
}

static FARPROC resolve_proc(HMODULE module, const char *function)
{
    FARPROC address = GetProcAddress(module, function);
    if (address)
        return address;
    /* AHK v2 Unicode fallback: try appending 'W' when exact symbol is absent. */
    int len = text_length(function);
    if (len > 0 && len < 250 && function[len - 1] != 'W' && function[len - 1] != 'A') {
        char with_w[256];
        int i;
        for (i = 0; i < len; i++)
            with_w[i] = function[i];
        with_w[len] = 'W';
        with_w[len + 1] = 0;
        address = GetProcAddress(module, with_w);
    }
    return address;
}

static int read_text(u64 address, int width, unsigned char *out)
{
    int length = 0;
    if (!address)
        return 0;
    if (IsBadReadPtr((const void *) (usize_t) address, (usize_t) width))
        return 0;
    for (;;) {
        int at;
        int nul = 1;
        for (at = 0; at < width; at++)
            if (((unsigned char *) (usize_t) address)[at])
                nul = 0;
        if (nul)
            break;
        for (at = 0; at < width; at++)
            out[length++] = ((unsigned char *) (usize_t) address)[at];
        address += (u64) width;
        if (length > TEXT_AREA - 16)
            break;
    }
    out[length] = 0;
    return length;
}

static void serve_control(HANDLE out, char **fields, int count_fields)
{
    const char *op = fields[0];
    if (same_text(op, "@load", 5) && op[5] == 0) {
        if (count_fields < 2) {
            answer_error(out, "Failed to load DLL.");
            return;
        }
        HMODULE m = load_dll(fields[1]);
        if (!m) {
            answer_error(out, "Failed to load DLL.");
            return;
        }
        say(out, "ok\t0000000000000001\t\n");
        return;
    }
    if (same_text(op, "@lasterror", 10) && op[10] == 0) {
        say(out, "ok\t");
        say_hex(out, (u64) saved_last_error);
        say(out, "\t\n");
        return;
    }
    if (same_text(op, "@read", 5) && op[5] == 0) {
        if (count_fields < 3) {
            answer_error(out, "Invalid read request.");
            return;
        }
        u64 addr = from_hex(fields[1], text_length(fields[1]));
        int len = from_decimal(fields[2]);
        if (!addr || len <= 0 || len > 1024 * 1024) {
            answer_error(out, "Invalid address.");
            return;
        }
        /* Shrink to readable prefix if a block read crosses an unmapped page boundary. */
        while (len > 0 && IsBadReadPtr((const void *) (usize_t) addr, (usize_t) len)) {
            if (len > 64)
                len /= 2;
            else
                len--;
        }
        if (len <= 0) {
            answer_error(out, "Invalid address.");
            return;
        }
        say(out, "ok\t");
        say_bytes(out, (const unsigned char *) (usize_t) addr, len);
        say(out, "\t\n");
        return;
    }
    if (same_text(op, "@write", 6) && op[6] == 0) {
        if (count_fields < 3) {
            answer_error(out, "Invalid write request.");
            return;
        }
        u64 addr = from_hex(fields[1], text_length(fields[1]));
        const char *hex = fields[2];
        int digits = 0;
        while (hex[digits] && digit(hex[digits]) >= 0)
            digits++;
        int len = digits / 2;
        if (!addr || len <= 0) {
            answer_error(out, "Invalid address.");
            return;
        }
        if (IsBadWritePtr((void *) (usize_t) addr, (usize_t) len)) {
            answer_error(out, "Invalid address.");
            return;
        }
        {
            unsigned char *dst = (unsigned char *) (usize_t) addr;
            int at;
            for (at = 0; at < len; at++)
                dst[at] = (unsigned char) from_hex(hex + at * 2, 2);
        }
        say(out, "ok\t0000000000000001\t\n");
        return;
    }
    answer_error(out, "The request is not a call.");
}

static void serve(HANDLE out, char **fields, int count_fields)
{
    const char *library = fields[0];
    const char *function = fields[1];
    const char *return_type = fields[2];
    int count = from_decimal(fields[3]);
    const struct kind *returns = kind_of(return_type);
    u64 words[MAX_ARGUMENTS];
    const struct kind *kinds_of[MAX_ARGUMENTS];
    unsigned char *dyn_allocs[MAX_ARGUMENTS];
    int is_address[MAX_ARGUMENTS];
    int block_length[MAX_ARGUMENTS];
    int index;

    for (index = 0; index < MAX_ARGUMENTS; index++) {
        dyn_allocs[index] = 0;
        is_address[index] = 0;
        block_length[index] = 0;
    }

    if (!returns) {
        answer_error(out, "Invalid return type.");
        return;
    }
    if (count > MAX_ARGUMENTS) {
        answer_error(out, "Too many arguments.");
        return;
    }
    if (count_fields < 4 + count * 2) {
        answer_error(out, "The request is not a call.");
        return;
    }
    {
        HMODULE module = load_dll(library);
        if (!module) {
            answer_error(out, "Failed to load DLL.");
            return;
        }
        {
            FARPROC address = resolve_proc(module, function);
            if (!address) {
                answer_error(out, "Call to nonexistent function.");
                return;
            }
            for (index = 0; index < count; index++) {
                char base[32];
                const struct kind *kind;
                const char *type = fields[4 + index * 2];
                const char *value_text = fields[5 + index * 2];
                int length = text_length(type);
                int address_argument = 0;
                u64 value = 0;
                int at;

                if (length && (type[length - 1] == '*' || type[length - 1] == 'P')) {
                    address_argument = 1;
                    length--;
                }
                if (length > 31)
                    length = 31;
                for (at = 0; at < length; at++)
                    base[at] = type[at];
                base[length] = 0;
                kind = kind_of(base);
                if (!kind) {
                    int k;
                    for (k = 0; k < index; k++)
                        free_mem(dyn_allocs[k]);
                    answer_error(out, "Invalid arg type.");
                    return;
                }
                is_address[index] = address_argument;

                if (kind->is_text || kind->is_buf) {
                    int digits = 0;
                    int bytes;
                    unsigned char *place;
                    while (value_text[digits] && digit(value_text[digits]) >= 0)
                        digits++;
                    bytes = digits / 2;
                    place = (unsigned char *) alloc_mem(bytes + 4);
                    if (!place) {
                        int k;
                        for (k = 0; k < index; k++)
                            free_mem(dyn_allocs[k]);
                        answer_error(out, "Out of memory.");
                        return;
                    }
                    for (at = 0; at < bytes; at++)
                        place[at] = (unsigned char) from_hex(value_text + at * 2, 2);
                    place[bytes] = 0;
                    place[bytes + 1] = 0;
                    dyn_allocs[index] = place;
                    value = (u64) (usize_t) place;
                    if (address_argument)
                        block_length[index] = bytes;
                } else if (kind->is_float) {
                    if (kind->width == 4)
                        value = from_hex(value_text, 8);
                    else
                        value = from_hex(value_text, 16);
                    if (address_argument) {
                        unsigned char *block = block_area[index];
                        for (at = 0; at < kind->width; at++)
                            block[at] = (unsigned char) ((value >> (at * 8)) & 255);
                        block_length[index] = kind->width;
                        value = (u64) (usize_t) block;
                    }
                } else {
                    value = narrow(from_hex(value_text, 16), kind);
                    if (address_argument) {
                        unsigned char *block = block_area[index];
                        for (at = 0; at < kind->width; at++)
                            block[at] = (unsigned char) ((value >> (at * 8)) & 255);
                        block_length[index] = kind->width;
                        value = (u64) (usize_t) block;
                    }
                }
                words[index] = value;
                kinds_of[index] = kind;
            }
#if defined(__x86_64__)
            invoke((u64) address, words, count);
            saved_last_error = GetLastError();
#else
            {
                u32 image[MAX_ARGUMENTS * 2];
                int slots = 0;
                int at;
                for (at = count - 1; at >= 0; at--) {
                    u64 word = words[at];
                    if (kinds_of[at]->width == 8) {
                        image[slots++] = (u32) (word >> 32);
                        image[slots++] = (u32) word;
                    } else
                        image[slots++] = (u32) word;
                }
                integer_answer = invoke((u32) address, image, slots);
                saved_last_error = GetLastError();
                if (!returns->is_float && returns->width != 8)
                    integer_answer = (u64) (u32) integer_answer;
                if (returns->is_float)
                    float_answer = take_float();
            }
#endif
        }
    }

    say(out, "ok\t");
    if (returns->is_float) {
#if !defined(__x86_64__)
        if (returns->width == 4) {
            union {
                u64 bits;
                double number;
            } wide;
            union {
                float number;
                u32 bits;
            } narrow_f;
            wide.bits = float_answer;
            narrow_f.number = (float) wide.number;
            float_answer = (u64) narrow_f.bits;
        }
#endif
        say_hex(out, float_answer);
    } else if (returns->is_text) {
        int length = read_text(integer_answer, returns->character_width, answer_bytes);
        say_bytes(out, answer_bytes, length);
    } else {
        say_hex(out, integer_answer);
    }
    say(out, "\t");

    for (index = 0; index < count; index++) {
        if (!is_address[index])
            continue;
        if (dyn_allocs[index])
            say_bytes(out, dyn_allocs[index], block_length[index]);
        else
            say_bytes(out, block_area[index], block_length[index]);
        say(out, "\t");
    }
    say(out, "\n");

    for (index = 0; index < count; index++) {
        if (!dyn_allocs[index])
            continue;
        if (kinds_of[index] && kinds_of[index]->is_buf)
            retain_buf_mem(dyn_allocs[index]);
        else
            free_mem(dyn_allocs[index]);
    }
}

int raven_entry(void)
{
    HANDLE out = GetStdHandle(STD_OUTPUT_HANDLE);
    HANDLE in = GetStdHandle(STD_INPUT_HANDLE);
    int line_cap = 262144; /* 256 KB initial; grows dynamically if needed */
    char *line = (char *) alloc_mem(line_cap);
    int length = 0;
    if (!line)
        return 1;
    for (;;) {
        u32 read = 0;
        int at;
        if (!ReadFile(in, chunk, (u32) sizeof(chunk), &read, 0) || !read)
            break;
        for (at = 0; at < (int) read; at++) {
            if (chunk[at] == '\n') {
                if (length > 0 && line[length - 1] == '\r')
                    length--;
                line[length] = 0;
                {
                    static char *fields[MAX_ARGUMENTS * 2 + 8];
                    int count_fields = 0;
                    char *cursor = line;
                    int field;
                    fields[count_fields++] = cursor;
                    for (field = 0; cursor[field]; field++)
                        if (cursor[field] == '\t') {
                            cursor[field] = 0;
                            if (count_fields < (int) (sizeof(fields) / sizeof(fields[0])))
                                fields[count_fields++] = cursor + field + 1;
                        }
                    if (count_fields >= 1 && fields[0][0] == '@')
                        serve_control(out, fields, count_fields);
                    else if (count_fields >= 4)
                        serve(out, fields, count_fields);
                    else
                        answer_error(out, "The request is not a call.");
                }
                length = 0;
            } else {
                if (length + 2 >= line_cap) {
                    int next_cap = line_cap * 2;
                    if (next_cap <= 32 * 1024 * 1024) {
                        char *next = (char *) alloc_mem(next_cap);
                        if (next) {
                            int i;
                            for (i = 0; i < length; i++)
                                next[i] = line[i];
                            free_mem(line);
                            line = next;
                            line_cap = next_cap;
                        }
                    }
                }
                if (length + 1 < line_cap)
                    line[length++] = chunk[at];
            }
        }
    }
    free_mem(line);
    return 0;
}
