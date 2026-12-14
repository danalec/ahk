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

/* ---------------------------------------------------------------- the COM */

/* The ProgIDs that only exist on Windows. The object is made by the guest
 * (the raven or Wine), and the host asks it for its members by name. Every
 * text travels as the hex of its UTF-8, and a value travels as its kind and
 * its hex or its decimal.
 *
 *   @com_create  \t progid_hex                     -> ok \t id \t
 *   @com_get     \t id \t name_hex \t count \t (kind \t value) ... -> ok \t kind \t value \t
 *   @com_put     \t id \t name_hex \t count \t (kind \t value) ... -> ok \t 0000000000000001 \t
 *   @com_call    \t id \t name_hex \t count \t (kind \t value) ... -> ok \t kind \t value \t
 *   @com_release \t id                             -> ok \t 0000000000000001 \t
 *
 * A read that carries no count is the read of the guest that came before,
 * and it has no argument. A write that carries `kind value` in the place of
 * the count is the write of a single value, the way it was before.
 *
 * The arguments of the COM are the reverse of the ones of the script: the
 * last one is the first of the machine. The value of a write is the last
 * argument of the script, and the machine names it with `DISPID_PROPERTYPUT`;
 * the arguments before it are the ones that name the place of the value.
 *
 * The kinds are `str` (the hex of the UTF-8), `int` (a decimal), `dbl` (the
 * hex of the eight bytes of the IEEE 754), `bool` (`0` or `1`), `obj` (the
 * id of another object of the guest), `empty` and `unsupported` (the
 * VARTYPE the bridge does not carry).
 */

typedef struct {
    u32 data1;
    u16 data2;
    u16 data3;
    unsigned char data4[8];
} com_guid;

/* The VARIANT of the machine is twenty-four bytes: the kind, three words
 * that are kept, and a union of sixteen bytes. The value of every kind the
 * bridge carries is the first eight bytes of that union, and the machine
 * writes the whole of it: a place of sixteen bytes let `VariantInit` and
 * the answer of `Invoke` spill eight bytes over what came after them. */
typedef struct {
    unsigned short vt;
    unsigned short reserved1;
    unsigned short reserved2;
    unsigned short reserved3;
    u64 value;
    u64 reserved4;
} com_variant;

_Static_assert(sizeof(com_variant) == 24, "the VARIANT of the machine is twenty-four bytes");

typedef struct {
    com_variant *arguments;
    int *named;
    u32 count;
    u32 count_named;
} com_params;

#define COM_OBJECTS 64
#define COM_TEXT 65536
#define VT_EMPTY_ 0
#define VT_NULL_ 1
#define VT_I2_ 2
#define VT_I4_ 3
#define VT_R4_ 4
#define VT_R8_ 5
#define VT_BSTR_ 8
#define VT_DISPATCH_ 9
#define VT_BOOL_ 11
#define VT_UNKNOWN_ 13
#define VT_UI4_ 19
#define VT_I8_ 20
#define VT_VARIANT_ 12
#define VT_ARRAY_ 0x2000
#define VT_BYREF_ 0x4000

static void *com_objects[COM_OBJECTS];
static int com_ready = 0;
static HMODULE com_ole32;
static HMODULE com_oleaut;
static int(__stdcall *com_co_initialize)(void *, u32);
static int(__stdcall *com_clsid_from_progid)(const u16 *, com_guid *);
static int(__stdcall *com_clsid_from_string)(const u16 *, com_guid *);
static int(__stdcall *com_co_create)(com_guid *, void *, u32, com_guid *, void **);
static u16 *(__stdcall *com_sys_alloc)(const u16 *);
static void(__stdcall *com_sys_free)(u16 *);
static void(__stdcall *com_variant_init)(com_variant *);
static int(__stdcall *com_variant_clear)(com_variant *);
static u32(__stdcall *com_sa_get_dim)(void *);
static int(__stdcall *com_sa_get_lbound)(void *, u32, int *);
static int(__stdcall *com_sa_get_ubound)(void *, u32, int *);
static int(__stdcall *com_sa_get_element)(void *, const int *, void *);

static void say_decimal(HANDLE out, long long number)
{
    char text[24];
    int at = 23;
    int negative = number < 0;
    unsigned long long value = negative ? (unsigned long long) (-number) : (unsigned long long) number;
    text[at] = 0;
    do {
        text[--at] = (char) ('0' + (value % 10));
        value /= 10;
    } while (value);
    if (negative)
        text[--at] = '-';
    write_all(out, text + at, 23 - at);
}

static int com_load(void)
{
    if (com_ready)
        return 1;
    com_ole32 = load_dll("ole32.dll");
    com_oleaut = load_dll("oleaut32.dll");
    if (!com_ole32 || !com_oleaut)
        return 0;
    com_co_initialize = (int(__stdcall *)(void *, u32)) resolve_proc(com_ole32, "CoInitializeEx");
    com_clsid_from_progid = (int(__stdcall *)(const u16 *, com_guid *)) resolve_proc(com_ole32, "CLSIDFromProgID");
    /* The class identifier written as a string: the classes the machine of
     * Windows registers by their number and not by a name. It is not
     * required: a guest without it answers the `ProgID`s alone. */
    com_clsid_from_string = (int(__stdcall *)(const u16 *, com_guid *)) resolve_proc(com_ole32, "CLSIDFromString");
    com_co_create = (int(__stdcall *)(com_guid *, void *, u32, com_guid *, void **)) resolve_proc(com_ole32, "CoCreateInstance");
    com_sys_alloc = (u16 *(__stdcall *)(const u16 *)) resolve_proc(com_oleaut, "SysAllocString");
    com_sys_free = (void(__stdcall *)(u16 *)) resolve_proc(com_oleaut, "SysFreeString");
    com_variant_init = (void(__stdcall *)(com_variant *)) resolve_proc(com_oleaut, "VariantInit");
    com_variant_clear = (int(__stdcall *)(com_variant *)) resolve_proc(com_oleaut, "VariantClear");
    com_sa_get_dim = (u32(__stdcall *)(void *)) resolve_proc(com_oleaut, "SafeArrayGetDim");
    com_sa_get_lbound = (int(__stdcall *)(void *, u32, int *)) resolve_proc(com_oleaut, "SafeArrayGetLBound");
    com_sa_get_ubound = (int(__stdcall *)(void *, u32, int *)) resolve_proc(com_oleaut, "SafeArrayGetUBound");
    com_sa_get_element = (int(__stdcall *)(void *, const int *, void *)) resolve_proc(com_oleaut, "SafeArrayGetElement");
    if (!com_co_initialize || !com_clsid_from_progid || !com_co_create || !com_sys_alloc || !com_sys_free
        || !com_variant_init || !com_variant_clear)
        return 0;
    com_co_initialize(0, 2); /* COINIT_APARTMENTTHREADED */
    com_ready = 1;
    return 1;
}

static int com_bytes_of(const char *hex, unsigned char *out, int room)
{
    int digits = 0;
    int at;
    int length;
    while (hex[digits] && digit(hex[digits]) >= 0)
        digits++;
    length = digits / 2;
    if (length > room)
        length = room;
    for (at = 0; at < length; at++)
        out[at] = (unsigned char) from_hex(hex + at * 2, 2);
    return length;
}

static int com_wide_of(const unsigned char *bytes, int length, u16 *out, int room)
{
    int at = 0;
    int to = 0;
    while (at < length && to < room - 1) {
        unsigned char c = bytes[at];
        if (c < 0x80) {
            out[to++] = (u16) c;
            at++;
        } else if ((c & 0xE0) == 0xC0 && at + 1 < length) {
            out[to++] = (u16) (((c & 0x1F) << 6) | (bytes[at + 1] & 0x3F));
            at += 2;
        } else if ((c & 0xF0) == 0xE0 && at + 2 < length) {
            out[to++] = (u16) (((c & 0x0F) << 12) | ((bytes[at + 1] & 0x3F) << 6) | (bytes[at + 2] & 0x3F));
            at += 3;
        } else {
            out[to++] = (u16) c;
            at++;
        }
    }
    out[to] = 0;
    return to;
}

static int com_utf8_of(const u16 *text, int length, unsigned char *out, int room)
{
    int at = 0;
    int to = 0;
    while (at < length && to < room - 4) {
        u32 c = text[at++];
        if (c < 0x80) {
            out[to++] = (unsigned char) c;
        } else if (c < 0x800) {
            out[to++] = (unsigned char) (0xC0 | (c >> 6));
            out[to++] = (unsigned char) (0x80 | (c & 0x3F));
        } else {
            out[to++] = (unsigned char) (0xE0 | (c >> 12));
            out[to++] = (unsigned char) (0x80 | ((c >> 6) & 0x3F));
            out[to++] = (unsigned char) (0x80 | (c & 0x3F));
        }
    }
    return to;
}

static int com_keep(void *object)
{
    int at;
    for (at = 0; at < COM_OBJECTS; at++) {
        if (!com_objects[at]) {
            com_objects[at] = object;
            return at;
        }
    }
    return -1;
}

static void **com_table(void *object)
{
    return *(void ***) object;
}

static int com_ids_of(void *object, u16 *name, int *id)
{
    return ((int(__stdcall *)(void *, com_guid *, u16 **, u32, u32, int *)) com_table(object)[5])(
        object, 0, &name, 1, 0x0400, id);
}

/* The number of a member. The empty name is the member by default: the
 * machine of Windows answers `DISPID_VALUE` for it and the guest of the box
 * refuses it, so the name is asked for first and the number of the member
 * by default is taken when the name is empty and the machine refused it. */
static int com_id_of(void *object, u16 *name, int *id)
{
    if (com_ids_of(object, name, id) == 0)
        return 0;
    if (name[0] != 0)
        return 1;
    *id = 0;
    return 0;
}

/* Whether a text is a decimal number. */
static int is_decimal(const char *text)
{
    int at = 0;
    if (text[0] == '-' || text[0] == '+')
        at = 1;
    if (!text[at])
        return 0;
    for (; text[at]; at++) {
        if (digit(text[at]) < 0)
            return 0;
    }
    return 1;
}

/* The number of a failure of the COM, in the shape the host turns into the
 * word of the machine: the number is the one `Invoke` gave. */
static void say_failure(HANDLE out, int code)
{
    say(out, "error\t0x");
    say_hex(out, (u64) (u32) code);
    say(out, "\t\n");
}

static int com_invoke(void *object, int id, u32 flags, com_params *params, com_variant *result)
{
    return ((int(__stdcall *)(void *, int, com_guid *, u32, u32, com_params *, com_variant *, void *, u32 *))
        com_table(object)[6])(object, id, 0, 0x0400, flags, params, result, 0, 0);
}

static u32 com_release(void *object)
{
    return ((u32(__stdcall *)(void *)) com_table(object)[2])(object);
}

static u32 com_add_ref(void *object)
{
    return ((u32(__stdcall *)(void *)) com_table(object)[1])(object);
}

/* The VARIANT of a kind and a value: the text is a BSTR, the number is an
 * I4, the double is an R8 read from its eight bytes, the boolean is a
 * VARIANT_BOOL. */
static int com_variant_of(const char *kind, const char *value, com_variant *out)
{
    static unsigned char bytes[COM_TEXT];
    static u16 wide[COM_TEXT];
    com_variant_init(out);
    if (same_text(kind, "str", 3) && kind[3] == 0) {
        int length = com_bytes_of(value, bytes, COM_TEXT);
        com_wide_of(bytes, length, wide, COM_TEXT);
        out->vt = VT_BSTR_;
        out->value = (u64) (usize_t) com_sys_alloc(wide);
        return out->value != 0;
    }
    if (same_text(kind, "int", 3) && kind[3] == 0) {
        out->vt = VT_I4_;
        out->value = (u64) (long long) from_decimal(value);
        return 1;
    }
    if (same_text(kind, "dbl", 3) && kind[3] == 0) {
        com_bytes_of(value, bytes, 8);
        out->vt = VT_R8_;
        out->value = 0;
        {
            unsigned char *place = (unsigned char *) &out->value;
            int at;
            for (at = 0; at < 8; at++)
                place[at] = bytes[at];
        }
        return 1;
    }
    if (same_text(kind, "bool", 4) && kind[4] == 0) {
        out->vt = VT_BOOL_;
        out->value = (value[0] == '1') ? (u64) -1 : 0;
        return 1;
    }
    if (same_text(kind, "obj", 3) && kind[3] == 0) {
        int slot = from_decimal(value);
        if (slot < 0 || slot >= COM_OBJECTS || !com_objects[slot])
            return 0;
        out->vt = VT_DISPATCH_;
        out->value = (u64) (usize_t) com_objects[slot];
        /* The VARIANT owns one reference and the table keeps the other. */
        com_add_ref(com_objects[slot]);
        return 1;
    }
    return 0;
}

static void com_answer_elem(HANDLE out, com_variant *value, unsigned char *utf8)
{
    switch (value->vt & 0x0FFF) {
    case VT_BSTR_: {
        u16 *text = (u16 *) (usize_t) value->value;
        int length = 0;
        int bytes;
        if (text)
            while (text[length])
                length++;
        bytes = com_utf8_of(text, length, utf8, COM_TEXT);
        say(out, "s:");
        say_bytes(out, utf8, bytes);
        return;
    }
    case VT_I2_:
    case VT_I4_:
    case VT_UI4_:
    case VT_I8_: {
        long long number = (long long) value->value;
        u16 base = value->vt & 0x0FFF;
        if (base == VT_I2_)
            number = (short) number;
        if (base == VT_I4_ || base == VT_UI4_)
            number = (int) (u32) number;
        say(out, "i:");
        say_decimal(out, number);
        return;
    }
    case VT_R4_: {
        float f;
        double d;
        unsigned char *dst = (unsigned char *) &f;
        const unsigned char *src = (const unsigned char *) &value->value;
        dst[0] = src[0];
        dst[1] = src[1];
        dst[2] = src[2];
        dst[3] = src[3];
        d = (double) f;
        say(out, "d:");
        say_bytes(out, (const unsigned char *) &d, 8);
        return;
    }
    case VT_R8_:
        say(out, "d:");
        say_bytes(out, (const unsigned char *) &value->value, 8);
        return;
    case VT_BOOL_:
        say(out, (value->value & 0xFFFF) ? "b:1" : "b:0");
        return;
    case VT_DISPATCH_:
    case VT_UNKNOWN_: {
        void *child = (void *) (usize_t) value->value;
        if (child) {
            int slot;
            com_add_ref(child);
            slot = com_keep(child);
            say(out, (value->vt & 0x0FFF) == VT_UNKNOWN_ ? "u:" : "o:");
            say_decimal(out, slot);
        } else {
            say(out, "e:");
        }
        return;
    }
    default:
        say(out, "e:");
        return;
    }
}

static void com_answer_array(HANDLE out, u16 vt, void *parray, unsigned char *utf8)
{
    int lbounds[8];
    int counts[8];
    int indices[8];
    u32 dim_count;
    u32 d;
    int total = 1;
    int step;
    u16 elem_vt = vt & 0x0FFF;
    u16 clean_vt = vt & ~VT_BYREF_;

    if (!parray || !com_sa_get_dim || !com_sa_get_lbound || !com_sa_get_ubound || !com_sa_get_element) {
        say(out, "ok\tarr\t");
        say_decimal(out, (long long) clean_vt);
        say(out, ";0:0;\t\n");
        return;
    }
    dim_count = com_sa_get_dim(parray);
    if (dim_count == 0 || dim_count > 8) {
        say(out, "ok\tarr\t");
        say_decimal(out, (long long) clean_vt);
        say(out, ";0:0;\t\n");
        return;
    }
    for (d = 0; d < dim_count; d++) {
        int lb = 0;
        int ub = -1;
        if (com_sa_get_lbound(parray, d + 1, &lb) < 0 || com_sa_get_ubound(parray, d + 1, &ub) < 0) {
            say(out, "ok\tarr\t");
            say_decimal(out, (long long) clean_vt);
            say(out, ";0:0;\t\n");
            return;
        }
        lbounds[d] = lb;
        counts[d] = (ub >= lb) ? (ub - lb + 1) : 0;
        indices[d] = lb;
        total *= counts[d];
    }
    say(out, "ok\tarr\t");
    say_decimal(out, (long long) clean_vt);
    say(out, ";");
    for (d = 0; d < dim_count; d++) {
        if (d > 0)
            say(out, ",");
        say_decimal(out, (long long) lbounds[d]);
        say(out, ":");
        say_decimal(out, (long long) counts[d]);
    }
    say(out, ";");
    for (step = 0; step < total; step++) {
        if (step > 0)
            say(out, ",");
        if (elem_vt == VT_VARIANT_) {
            com_variant elem;
            com_variant_init(&elem);
            if (com_sa_get_element(parray, indices, &elem) >= 0) {
                com_answer_elem(out, &elem, utf8);
            } else {
                say(out, "e:");
            }
            com_variant_clear(&elem);
        } else if (elem_vt == VT_BSTR_) {
            u16 *bstr = 0;
            if (com_sa_get_element(parray, indices, &bstr) >= 0 && bstr) {
                int len = 0;
                int bytes;
                while (bstr[len])
                    len++;
                bytes = com_utf8_of(bstr, len, utf8, COM_TEXT);
                say(out, "s:");
                say_bytes(out, utf8, bytes);
                com_sys_free(bstr);
            } else {
                say(out, "s:");
            }
        } else if (elem_vt == VT_I4_ || elem_vt == VT_UI4_) {
            int num = 0;
            com_sa_get_element(parray, indices, &num);
            say(out, "i:");
            say_decimal(out, (long long) num);
        } else if (elem_vt == VT_I2_) {
            short num = 0;
            com_sa_get_element(parray, indices, &num);
            say(out, "i:");
            say_decimal(out, (long long) num);
        } else if (elem_vt == VT_BOOL_) {
            short b = 0;
            com_sa_get_element(parray, indices, &b);
            say(out, b ? "b:1" : "b:0");
        } else if (elem_vt == VT_R8_) {
            u64 raw = 0;
            com_sa_get_element(parray, indices, &raw);
            say(out, "d:");
            say_bytes(out, (const unsigned char *) &raw, 8);
        } else if (elem_vt == VT_DISPATCH_ || elem_vt == VT_UNKNOWN_) {
            void *child = 0;
            if (com_sa_get_element(parray, indices, &child) >= 0 && child) {
                int slot = com_keep(child);
                say(out, elem_vt == VT_UNKNOWN_ ? "u:" : "o:");
                say_decimal(out, slot);
            } else {
                say(out, "e:");
            }
        } else {
            say(out, "i:0");
        }
        /* Increment row-major odometer. */
        {
            int idx_d;
            for (idx_d = (int) dim_count - 1; idx_d >= 0; idx_d--) {
                indices[idx_d]++;
                if (indices[idx_d] < lbounds[idx_d] + counts[idx_d])
                    break;
                indices[idx_d] = lbounds[idx_d];
            }
        }
    }
    say(out, "\t\n");
}

static void com_answer(HANDLE out, com_variant *value)
{
    static unsigned char utf8[COM_TEXT];
    if (value->vt & VT_ARRAY_) {
        void *parray = 0;
        if (value->vt & VT_BYREF_) {
            void **pp = (void **) (usize_t) value->value;
            if (pp)
                parray = *pp;
        } else {
            parray = (void *) (usize_t) value->value;
        }
        com_answer_array(out, value->vt, parray, utf8);
        return;
    }
    switch (value->vt) {
    case VT_BSTR_: {
        u16 *text = (u16 *) (usize_t) value->value;
        int length = 0;
        int bytes;
        if (text)
            while (text[length])
                length++;
        bytes = com_utf8_of(text, length, utf8, COM_TEXT);
        say(out, "ok\tstr\t");
        say_bytes(out, utf8, bytes);
        say(out, "\t\n");
        return;
    }
    case VT_I2_:
    case VT_I4_:
    case VT_UI4_:
    case VT_I8_: {
        long long number = (long long) value->value;
        if (value->vt == VT_I2_)
            number = (short) number;
        if (value->vt == VT_I4_ || value->vt == VT_UI4_)
            number = (int) (u32) number;
        say(out, "ok\tint\t");
        say_decimal(out, number);
        say(out, "\t\n");
        return;
    }
    case VT_R4_:
    case VT_R8_:
        say(out, "ok\tdbl\t");
        say_bytes(out, (const unsigned char *) &value->value, 8);
        say(out, "\t\n");
        return;
    case VT_BOOL_:
        say(out, "ok\tbool\t");
        say(out, value->value ? "1" : "0");
        say(out, "\t\n");
        return;
    case VT_DISPATCH_:
    case VT_UNKNOWN_: {
        void *child = (void *) (usize_t) value->value;
        if (child) {
            int slot;
            /* The VARIANT owns one reference and the table keeps another:
             * the clear of the caller releases the one of the VARIANT. */
            com_add_ref(child);
            slot = com_keep(child);
            /* `unk` is an object that does not know dispatch. */
            say(out, value->vt == VT_UNKNOWN_ ? "ok\tunk\t" : "ok\tobj\t");
            say_decimal(out, slot);
            say(out, "\t\n");
        } else {
            say(out, "ok\tempty\t\t\n");
        }
        return;
    }
    case VT_EMPTY_:
    case VT_NULL_:
        say(out, "ok\tempty\t\t\n");
        return;
    default:
        say(out, "ok\tunsupported\t");
        say_decimal(out, (long long) value->vt);
        say(out, "\t\n");
        return;
    }
}

/* ------------------------------------------- the classes the helper makes */

/* The classes the helper makes itself: the enumerator of the installed
 * applications of the machine, and the applications it hands out. The
 * machine of Windows registers both; the Wine of the box does not, and the
 * helper makes them over the packages of the machine -- the folders of
 * `/var/lib/pacman/local`, each one with a `desc` of its own. */

#define OUR_ENUMERATOR 1
#define OUR_APPLICATION 2
#define OUR_SLOTS 8
#define THE_MOST_APPLICATIONS 8192
#define THE_ROOM_OF_A_DESCRIPTION 65536
#define THE_FIELDS_OF_AN_APPLICATION 18

typedef struct {
    void **table;
    u32 references;
    int kind;
    int cursor;
    u16 *directory;
    u16 *fields[THE_FIELDS_OF_AN_APPLICATION];
} our_object;

typedef int(__stdcall *our_method)(void);

static our_method our_enumerator_table[OUR_SLOTS];
static our_method our_application_table[OUR_SLOTS];

/* The files of the machine, through the Windows of the guest. */
typedef struct {
    u32 attributes;
    u32 times[6];
    u32 size_high;
    u32 size_low;
    u32 reserved[2];
    u16 name[260];
    u16 alternate[14];
} find_data;

static HANDLE(__stdcall *file_find_first)(const u16 *, find_data *);
static BOOL(__stdcall *file_find_next)(HANDLE, find_data *);
static BOOL(__stdcall *file_find_close)(HANDLE);
static HANDLE(__stdcall *file_create)(const u16 *, u32, u32, void *, u32, u32, HANDLE);
static BOOL(__stdcall *file_close)(HANDLE);
static int file_api_state;

static u16 *the_applications[THE_MOST_APPLICATIONS];
static int the_count_of_the_applications;
static int the_list_is_made;

/* The functions of the files of the guest, asked of the kernel by their
 * names: the helper imports five functions of it and resolves the rest. */
static int the_file_api_is_loaded(void)
{
    HMODULE kernel32;
    if (file_api_state)
        return file_api_state == 2;
    file_api_state = 1;
    kernel32 = load_dll("kernel32.dll");
    if (!kernel32)
        return 0;
    file_find_first = (HANDLE(__stdcall *)(const u16 *, find_data *)) resolve_proc(kernel32, "FindFirstFileW");
    file_find_next = (BOOL(__stdcall *)(HANDLE, find_data *)) resolve_proc(kernel32, "FindNextFileW");
    file_find_close = (BOOL(__stdcall *)(HANDLE)) resolve_proc(kernel32, "FindClose");
    file_create = (HANDLE(__stdcall *)(const u16 *, u32, u32, void *, u32, u32, HANDLE)) resolve_proc(kernel32, "CreateFileW");
    file_close = (BOOL(__stdcall *)(HANDLE)) resolve_proc(kernel32, "CloseHandle");
    if (!file_find_first || !file_find_next || !file_find_close || !file_create || !file_close)
        return 0;
    file_api_state = 2;
    return 1;
}

static int the_length_of_a_wide(const u16 *text)
{
    int length = 0;
    while (text[length])
        length++;
    return length;
}

static u16 the_upper_of_a_wide(u16 letter)
{
    if (letter >= 'a' && letter <= 'z')
        return (u16) (letter - 'a' + 'A');
    return letter;
}

static int the_same_wide(const u16 *left, const u16 *right)
{
    int at;
    for (at = 0; left[at] && right[at]; at++)
        if (the_upper_of_a_wide(left[at]) != the_upper_of_a_wide(right[at]))
            return 0;
    return left[at] == right[at];
}

static u16 *the_block_of_a_wide(const u16 *text, int length)
{
    u16 *block = (u16 *) alloc_mem((length + 1) * 2);
    int at;
    if (!block)
        return 0;
    for (at = 0; at < length; at++)
        block[at] = text[at];
    block[length] = 0;
    return block;
}

/* The folders of the packages of the machine: the list is made once, and
 * the folders `.` and `..` are not packages. */
static int the_list_of_the_applications_is_made(void)
{
    static const u16 pattern[] = L"Z:\\var\\lib\\pacman\\local\\*";
    find_data data;
    HANDLE handle;
    if (the_list_is_made)
        return the_count_of_the_applications > 0;
    the_list_is_made = 1;
    if (!the_file_api_is_loaded())
        return 0;
    handle = file_find_first(pattern, &data);
    if (handle == (HANDLE) -1 || !handle)
        return 0;
    do {
        if ((data.attributes & 0x10) && !the_same_wide(data.name, L".") && !the_same_wide(data.name, L"..")
            && the_count_of_the_applications < THE_MOST_APPLICATIONS) {
            u16 *name = the_block_of_a_wide(data.name, the_length_of_a_wide(data.name));
            if (name)
                the_applications[the_count_of_the_applications++] = name;
        }
    } while (file_find_next(handle, &data));
    file_find_close(handle);
    return the_count_of_the_applications > 0;
}

/* The value of a section of the `desc` of a package: a line that is the
 * name of the section between two percent signs, and the first line after
 * it. The answer is whether the section is there. */
static int the_section_of_the_description(unsigned char *bytes, int length, const char *name, u16 *out, int room)
{
    int at = 0;
    int in_the_section = 0;
    int name_length = text_length(name);
    while (at < length) {
        int start = at;
        int end;
        while (at < length && bytes[at] != '\n')
            at++;
        end = at;
        if (at < length)
            at++;
        if (end > start && bytes[end - 1] == '\r')
            end--;
        if (end > start && bytes[start] == '%' && bytes[end - 1] == '%') {
            in_the_section = (end - start - 2 == name_length)
                && same_text((const char *) bytes + start + 1, name, name_length);
            continue;
        }
        if (end == start) {
            in_the_section = 0;
            continue;
        }
        if (in_the_section) {
            com_wide_of(bytes + start, end - start, out, room);
            return 1;
        }
    }
    return 0;
}

/* The day of a Unix time, as the eight digits of a date: the way the
 * machine of Windows writes the date of an installation. */
static void the_day_of_the_unix_time(u64 seconds, u16 *out)
{
    u64 days = seconds / 86400;
    u64 z = days + 719468;
    u64 era = z / 146097;
    u64 doe = z - era * 146097;
    u64 yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    u64 year = yoe + era * 400;
    u64 doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    u64 mp = (5 * doy + 2) / 153;
    u64 day = doy - (153 * mp + 2) / 5 + 1;
    u64 month = mp < 10 ? mp + 3 : mp - 9;
    if (month <= 2)
        year++;
    out[0] = (u16) ('0' + (year / 1000) % 10);
    out[1] = (u16) ('0' + (year / 100) % 10);
    out[2] = (u16) ('0' + (year / 10) % 10);
    out[3] = (u16) ('0' + year % 10);
    out[4] = (u16) ('0' + (month / 10) % 10);
    out[5] = (u16) ('0' + month % 10);
    out[6] = (u16) ('0' + (day / 10) % 10);
    out[7] = (u16) ('0' + day % 10);
    out[8] = 0;
}

/* The path of the `desc` of a package, or of the folder of it. */
static void the_path_of_the_package(u16 *directory, int with_the_desc, u16 *out, int room)
{
    static const u16 folder[] = L"Z:\\var\\lib\\pacman\\local\\";
    static const u16 tail[] = L"\\desc";
    int at = 0;
    int index;
    for (index = 0; folder[index] && at < room - 16; index++)
        out[at++] = folder[index];
    for (index = 0; directory[index] && at < room - 16; index++)
        out[at++] = directory[index];
    if (with_the_desc)
        for (index = 0; tail[index] && at < room - 2; index++)
            out[at++] = tail[index];
    out[at] = 0;
}

/* The eighteen fields of an application, in the order of `APPINFODATA`:
 * the name, the version, the publisher, the product, the owner, the
 * company, the language, the url of the support, the telephone, the link of
 * the help, the place, the source, the date, the contact, the comments, the
 * image, the readme and the url of the updates.
 *
 * A package of pacman has a name, a version, a description, an url, a
 * packager, a repository and a date of installation; the other fields are
 * not facts of a package, and they stay empty. */
static void the_fields_of_the_application(our_object *self)
{
    static const char *const names[THE_FIELDS_OF_AN_APPLICATION] = {
        "NAME", "VERSION", "PACKAGER", "", "", "", "", "URL", "", "", "", "INSTALLED_DB", "INSTALLDATE", "", "DESC", "", "", ""
    };
    u16 path[512];
    u16 text[512];
    unsigned char *bytes;
    HANDLE handle;
    u32 read = 0;
    int at;
    for (at = 0; at < THE_FIELDS_OF_AN_APPLICATION; at++) {
        if (self->fields[at]) {
            free_mem(self->fields[at]);
            self->fields[at] = 0;
        }
    }
    the_path_of_the_package(self->directory, 1, path, 512);
    handle = file_create(path, 0x80000000, 1, 0, 3, 0x80, 0);
    if (handle == (HANDLE) -1 || !handle)
        return;
    bytes = (unsigned char *) alloc_mem(THE_ROOM_OF_A_DESCRIPTION);
    if (!bytes) {
        file_close(handle);
        return;
    }
    if (ReadFile(handle, bytes, THE_ROOM_OF_A_DESCRIPTION, &read, 0) && read > 0) {
        for (at = 0; at < THE_FIELDS_OF_AN_APPLICATION; at++) {
            if (!names[at][0])
                continue;
            if (!the_section_of_the_description(bytes, (int) read, names[at], text, 512))
                continue;
            if (at == 12) {
                /* The date of the installation is the day of the Unix time. */
                u64 seconds = 0;
                int digit_at;
                for (digit_at = 0; text[digit_at]; digit_at++)
                    if (text[digit_at] >= '0' && text[digit_at] <= '9')
                        seconds = seconds * 10 + (u64) (text[digit_at] - '0');
                the_day_of_the_unix_time(seconds, text);
                self->fields[at] = the_block_of_a_wide(text, 8);
                continue;
            }
            self->fields[at] = the_block_of_a_wide(text, the_length_of_a_wide(text));
        }
        /* The place of the package is the folder of it. */
        the_path_of_the_package(self->directory, 0, text, 512);
        self->fields[10] = the_block_of_a_wide(text, the_length_of_a_wide(text));
    }
    free_mem(bytes);
    file_close(handle);
}

static int __stdcall our_query_interface(our_object *self, com_guid *iid, void **out)
{
    if (!out)
        return (int) 0x80004003; /* E_POINTER */
    *out = 0;
    return (int) 0x80004002; /* E_NOINTERFACE: the helper makes two interfaces and no other */
}

static u32 __stdcall our_add_ref(our_object *self)
{
    self->references++;
    return self->references;
}

static u32 __stdcall our_release(our_object *self)
{
    u32 references = self->references ? self->references - 1 : 0;
    int at;
    self->references = references;
    if (references)
        return references;
    for (at = 0; at < THE_FIELDS_OF_AN_APPLICATION; at++)
        free_mem(self->fields[at]);
    free_mem(self);
    return 0;
}

/* `IEnumInstalledApps::Next`: the next application, or `S_FALSE` when the
 * list is at its end. The application is kept in a place of the table of
 * the objects of the guest, so that the host can name it. */
static int __stdcall our_next(our_object *self, void **app)
{
    our_object *child;
    int slot;
    int at;
    if (!app)
        return (int) 0x80004003; /* E_POINTER */
    *app = 0;
    if (!the_list_of_the_applications_is_made())
        return 1; /* S_FALSE */
    if (self->cursor >= the_count_of_the_applications)
        return 1; /* S_FALSE */
    child = (our_object *) alloc_mem((int) sizeof(our_object));
    if (!child)
        return (int) 0x8007000E; /* E_OUTOFMEMORY */
    child->table = (void **) our_application_table;
    child->references = 1;
    child->kind = OUR_APPLICATION;
    child->cursor = 0;
    child->directory = the_applications[self->cursor];
    for (at = 0; at < THE_FIELDS_OF_AN_APPLICATION; at++)
        child->fields[at] = 0;
    self->cursor++;
    slot = com_keep(child);
    if (slot < 0) {
        free_mem(child);
        return (int) 0x8007000E;
    }
    *app = child;
    return 0; /* S_OK */
}

/* `IShellApp::GetAppInfo`: the eighteen fields of the application, in the
 * `APPINFODATA` the script made. */
static int __stdcall our_get_app_info(our_object *self, void *info)
{
    unsigned char *place = (unsigned char *) info;
    int at;
    if (!info)
        return (int) 0x80004003; /* E_POINTER */
    the_fields_of_the_application(self);
    for (at = 0; at < THE_FIELDS_OF_AN_APPLICATION; at++) {
        usize_t address = (usize_t) self->fields[at];
        unsigned char *field = place + 8 + at * (int) sizeof(void *);
        int byte;
        for (byte = 0; byte < (int) sizeof(void *); byte++)
            field[byte] = (unsigned char) ((address >> (byte * 8)) & 255);
    }
    return 0; /* S_OK */
}

static int __stdcall our_not_implemented(our_object *self)
{
    return (int) 0x80004001; /* E_NOTIMPL */
}

static void our_tables_are_made(void)
{
    int at;
    if (our_enumerator_table[0])
        return;
    for (at = 0; at < OUR_SLOTS; at++) {
        our_enumerator_table[at] = (our_method) our_not_implemented;
        our_application_table[at] = (our_method) our_not_implemented;
    }
    our_enumerator_table[0] = (our_method) our_query_interface;
    our_enumerator_table[1] = (our_method) our_add_ref;
    our_enumerator_table[2] = (our_method) our_release;
    our_enumerator_table[3] = (our_method) our_next;
    our_application_table[0] = (our_method) our_query_interface;
    our_application_table[1] = (our_method) our_add_ref;
    our_application_table[2] = (our_method) our_release;
    our_application_table[3] = (our_method) our_get_app_info;
}

/* Whether a name is the class of the enumerator of the installed
 * applications, which the helper makes itself. */
static int the_class_is_the_enumerator(const u16 *name)
{
    static const u16 clsid[] = L"{0B124F8F-91F0-11D1-B8B5-006008059382}";
    return the_same_wide(name, clsid);
}

/* The object of the enumerator, made by the helper. */
static our_object *the_enumerator_is_made(void)
{
    our_object *object = (our_object *) alloc_mem((int) sizeof(our_object));
    int at;
    if (!object)
        return 0;
    our_tables_are_made();
    object->table = (void **) our_enumerator_table;
    object->references = 1;
    object->kind = OUR_ENUMERATOR;
    object->cursor = 0;
    object->directory = 0;
    for (at = 0; at < THE_FIELDS_OF_AN_APPLICATION; at++)
        object->fields[at] = 0;
    return object;
}

/* The questions of the bridge that are not members of the object: a name
 * that starts with the byte 1 is one of them. A guest of an earlier build
 * answers the number of the machine for an unknown name (0x80020006), and
 * the host takes that for "the guest does not know the question".
 *
 * The question of this round is the source of the events of the object:
 *
 *   @com_get \t id \t 01736f75726365 \t 0        (the byte 1 and "source")
 *     ok \t notype \t      the object has no information of its type
 *     ok \t none \t        the type names no source of events by default
 *     ok \t machine \t 0x<hex of the number of the machine> \t
 *     ok \t source \t <hex of the sixteen bytes of the number of the source> \t
 *
 * `none` is the condition the v2.0.33 answers with `E_NOINTERFACE` on
 * Windows, measured on the `WinHttp.WinHttpRequest.5.1`: a class whose type
 * information names no default source. The places of the table of a type
 * information are the ones the tree calls on Windows: 3 is `GetTypeAttr`, 8
 * is `GetRefTypeOfImplType`, 9 is `GetImplTypeFlags`, 14 is `GetRefTypeInfo`
 * and 19 is `ReleaseTypeAttr`. The flags of an implementation that is a
 * default source are `IMPLTYPEFLAG_FDEFAULT | IMPLTYPEFLAG_FSOURCE`, one
 * and two, three. */
static const com_guid COM_ICPC = {0xB196B284, 0xBAB4, 0x101A, {0xB6, 0x9C, 0x00, 0xAA, 0x00, 0x34, 0x1D, 0x07}};

#if defined(__x86_64__)
#define COM_IMPL_TYPES_OFFSET 52
#else
#define COM_IMPL_TYPES_OFFSET 48
#endif

static void com_give_back(void *object)
{
    if (object) {
        u32(__stdcall *release)(void *) = (u32(__stdcall *)(void *)) com_table(object)[2];
        release(object);
    }
}

static void com_say_bytes(HANDLE out, const unsigned char *bytes, int length)
{
    static const char digits[] = "0123456789abcdef";
    int at;
    for (at = 0; at < length; at++) {
        char pair[2];
        pair[0] = digits[bytes[at] >> 4];
        pair[1] = digits[bytes[at] & 15];
        write_all(out, pair, 2);
    }
}

static void com_answer_source(HANDLE out, void *object)
{
    void *info = 0;
    void *attr = 0;
    void *source = 0;
    void *source_attr = 0;
    void *container = 0;
    void *point = 0;
    int(__stdcall *type_info)(void *, u32, u32, void **);
    int(__stdcall *type_attr)(void *, void **);
    int(__stdcall *release_attr)(void *, void *);
    int(__stdcall *flags_of)(void *, u32, int *);
    int(__stdcall *reference_of)(void *, u32, u32 *);
    int(__stdcall *information_of)(void *, u32, void **);
    int(__stdcall *query)(void *, const com_guid *, void **);
    int(__stdcall *find)(void *, const com_guid *, void **);
    u32 impls;
    u32 index;

    say(out, "ok\t");
    type_info = (int(__stdcall *)(void *, u32, u32, void **)) com_table(object)[4];
    if (type_info(object, 0, 0, &info) < 0 || !info) {
        say(out, "notype\t\t\n");
        return;
    }
    type_attr = (int(__stdcall *)(void *, void **)) com_table(info)[3];
    release_attr = (int(__stdcall *)(void *, void *)) com_table(info)[19];
    if (type_attr(info, &attr) < 0 || !attr) {
        com_give_back(info);
        say(out, "notype\t\t\n");
        return;
    }
    impls = *(u16 *) ((unsigned char *) attr + COM_IMPL_TYPES_OFFSET);
    flags_of = (int(__stdcall *)(void *, u32, int *)) com_table(info)[9];
    reference_of = (int(__stdcall *)(void *, u32, u32 *)) com_table(info)[8];
    information_of = (int(__stdcall *)(void *, u32, void **)) com_table(info)[14];
    for (index = 0; index < impls && index < 16; index++) {
        int flags = 0;
        u32 reference = 0;
        com_guid number;
        int failure;
        if (flags_of(info, index, &flags) < 0 || flags != 3)
            continue;
        if (reference_of(info, index, &reference) < 0)
            continue;
        if (information_of(info, reference, &source) < 0 || !source)
            continue;
        /* The number of the source is the first field of its attributes. */
        {
            int(__stdcall *source_attr_of)(void *, void **) = (int(__stdcall *)(void *, void **)) com_table(source)[3];
            int(__stdcall *source_release_attr)(void *, void *) = (int(__stdcall *)(void *, void *)) com_table(source)[19];
            if (source_attr_of(source, &source_attr) < 0 || !source_attr) {
                com_give_back(source);
                source = 0;
                continue;
            }
            number = *(com_guid *) source_attr;
            source_release_attr(source, source_attr);
        }
        /* The container of the connection points, and the point of the
         * source in it: both are the answers of the machine. */
        query = (int(__stdcall *)(void *, const com_guid *, void **)) com_table(object)[0];
        failure = query(object, &COM_ICPC, &container);
        if (failure >= 0 && container) {
            find = (int(__stdcall *)(void *, const com_guid *, void **)) com_table(container)[4];
            failure = find(container, &number, &point);
        }
        if (failure >= 0 && point) {
            com_give_back(point);
            say(out, "source\t");
            com_say_bytes(out, (const unsigned char *) &number, 16);
            say(out, "\t\n");
        } else {
            say(out, "machine\t0x");
            say_hex(out, (u64) (u32) failure);
            say(out, "\t\n");
        }
        if (container)
            com_give_back(container);
        com_give_back(source);
        release_attr(info, attr);
        com_give_back(info);
        return;
    }
    release_attr(info, attr);
    com_give_back(info);
    say(out, "none\t\t\n");
}

static void serve_com(HANDLE out, char **fields, int count_fields)
{
    const char *op = fields[0];
    static unsigned char bytes[COM_TEXT];
    static u16 wide[COM_TEXT];

    if (same_text(op, "@com_create", 11) && op[11] == 0) {
        com_guid clsid;
        com_guid iid = {0x00020400, 0, 0, {0xC0, 0, 0, 0, 0, 0, 0, 0x46}};
        void *object = 0;
        int slot;
        int length;
        if (count_fields < 2) {
            answer_error(out, "The request is not a creation.");
            return;
        }
        if (!com_load()) {
            answer_error(out, "The guest has no COM.");
            return;
        }
        length = com_bytes_of(fields[1], bytes, COM_TEXT);
        com_wide_of(bytes, length, wide, COM_TEXT);
        /* The class the helper makes itself: the enumerator of the
         * installed applications of the machine. */
        if (the_class_is_the_enumerator(wide)) {
            our_object *enumerator = the_enumerator_is_made();
            if (!enumerator) {
                answer_error(out, "The guest holds no more objects.");
                return;
            }
            slot = com_keep(enumerator);
            if (slot < 0) {
                free_mem(enumerator);
                answer_error(out, "The guest holds no more objects.");
                return;
            }
            say(out, "ok\t");
            say_decimal(out, slot);
            say(out, "\t\n");
            return;
        }
        /* A name that is written as a class identifier is asked for by its
         * string, and every other name is a `ProgID`. */
        if (wide[0] == '{') {
            if (!com_clsid_from_string || com_clsid_from_string(wide, &clsid) != 0) {
                answer_error(out, "(0x800401F3) Invalid class string");
                return;
            }
        } else if (com_clsid_from_progid(wide, &clsid) != 0) {
            answer_error(out, "(0x800401F3) Invalid class string");
            return;
        }
        /* The interface the script names, when it names one: the object is
         * made for it, and it is not the dispatch of the object. */
        if (count_fields >= 3) {
            int length_of_the_iid = com_bytes_of(fields[2], bytes, COM_TEXT);
            com_wide_of(bytes, length_of_the_iid, wide, COM_TEXT);
            if (!com_clsid_from_string || com_clsid_from_string(wide, &iid) != 0) {
                answer_error(out, "(0x80004002) No such interface supported");
                return;
            }
        }
        if (com_co_create(&clsid, 0, 1 | 4, &iid, &object) != 0 || !object) {
            answer_error(out, "(0x80040154) Class not registered");
            return;
        }
        slot = com_keep(object);
        if (slot < 0) {
            com_release(object);
            answer_error(out, "The guest holds no more objects.");
            return;
        }
        say(out, "ok\t");
        say_decimal(out, slot);
        say(out, "\t\n");
        return;
    }

    if (same_text(op, "@com_release", 12) && op[12] == 0) {
        int slot;
        if (count_fields < 2) {
            answer_error(out, "The request is not a release.");
            return;
        }
        slot = from_decimal(fields[1]);
        if (slot < 0 || slot >= COM_OBJECTS || !com_objects[slot]) {
            answer_error(out, "The object is not there.");
            return;
        }
        com_release(com_objects[slot]);
        com_objects[slot] = 0;
        say(out, "ok\t0000000000000001\t\n");
        return;
    }

    if (same_text(op, "@com_slot", 9) && op[9] == 0) {
        /* The place of an object of the guest, by the pointer that a method
         * of the guest answered: the host names the object with the place
         * from then on. */
        int slot;
        u64 pointer;
        if (count_fields < 2) {
            answer_error(out, "The request is not a place.");
            return;
        }
        pointer = from_hex(fields[1], 16);
        for (slot = 0; slot < COM_OBJECTS; slot++) {
            if (com_objects[slot] && (u64) (usize_t) com_objects[slot] == pointer) {
                say(out, "ok\t");
                say_decimal(out, slot);
                say(out, "\t\n");
                return;
            }
        }
        answer_error(out, "The pointer is not an object of the guest.");
        return;
    }

    if (same_text(op, "@com_get", 8) && op[8] == 0) {
        int slot;
        int id = 0;
        int length;
        int count = 0;
        int first = 3;
        int at;
        void *object;
        com_params params;
        com_variant result;
        com_variant arguments[MAX_ARGUMENTS];
        if (count_fields < 3) {
            answer_error(out, "The request is not a read.");
            return;
        }
        slot = from_decimal(fields[1]);
        if (slot < 0 || slot >= COM_OBJECTS || !com_objects[slot]) {
            answer_error(out, "The object is not there.");
            return;
        }
        /* A read that carries no count is the one of the guest that came
         * before: it has no argument. */
        if (count_fields >= 4) {
            count = from_decimal(fields[3]);
            first = 4;
        }
        if (count < 0 || count > MAX_ARGUMENTS || count_fields < first + count * 2) {
            answer_error(out, "The request is not a read.");
            return;
        }
        object = com_objects[slot];
        length = com_bytes_of(fields[2], bytes, COM_TEXT);
        /* A name that starts with the byte 1 is a question of the bridge and
         * not a member of the object. */
        if (length == 7 && bytes[0] == 1 && same_text((const char *) bytes + 1, "source", 6)) {
            com_answer_source(out, object);
            return;
        }
        com_wide_of(bytes, length, wide, COM_TEXT);
        if (com_id_of(object, wide, &id) != 0) {
            say_failure(out, (int) 0x80020006);
            return;
        }
        /* The arguments of the COM are in the reverse order of the call. */
        for (at = 0; at < count; at++) {
            if (!com_variant_of(fields[first + at * 2], fields[first + 1 + at * 2], &arguments[count - 1 - at])) {
                int done;
                for (done = 0; done < at; done++)
                    com_variant_clear(&arguments[count - 1 - done]);
                answer_error(out, "The value is not one the bridge carries.");
                return;
            }
        }
        /* The machine wants a real `DISPPARAMS` even when there is no
         * argument: the null pointer makes some objects fall. */
        params.arguments = arguments;
        params.named = 0;
        params.count = (u32) count;
        params.count_named = 0;
        com_variant_init(&result);
        /* A member may be a property, a method or both: the read asks for
         * the two, the way a script that writes `obj.Name` does. */
        if (com_invoke(object, id, 3 /* DISPATCH_METHOD | DISPATCH_PROPERTYGET */, &params, &result) != 0) {
            int code;
            com_variant_clear(&result);
            com_variant_init(&result);
            code = (int) com_invoke(object, id, 2 /* DISPATCH_PROPERTYGET */, &params, &result);
            if (code != 0) {
                com_variant_clear(&result);
                com_variant_init(&result);
                code = (int) com_invoke(object, id, 1 /* DISPATCH_METHOD */, &params, &result);
            }
            if (code != 0) {
                com_variant_clear(&result);
                for (at = 0; at < count; at++)
                    com_variant_clear(&arguments[at]);
                say_failure(out, code);
                return;
            }
        }
        com_answer(out, &result);
        com_variant_clear(&result);
        for (at = 0; at < count; at++)
            com_variant_clear(&arguments[at]);
        return;
    }

    if (same_text(op, "@com_put", 8) && op[8] == 0) {
        int slot;
        int id = 0;
        int length;
        int named = -3; /* DISPID_PROPERTYPUT */
        int count;
        int first;
        int at;
        int code;
        void *object;
        com_params params;
        com_variant arguments[MAX_ARGUMENTS];
        if (count_fields < 5) {
            answer_error(out, "The request is not a write.");
            return;
        }
        slot = from_decimal(fields[1]);
        if (slot < 0 || slot >= COM_OBJECTS || !com_objects[slot]) {
            answer_error(out, "The object is not there.");
            return;
        }
        /* A write that carries `kind value` in the place of the count is
         * the write of a single value, the way it was before. */
        if (is_decimal(fields[3])) {
            count = from_decimal(fields[3]);
            first = 4;
        } else {
            count = 1;
            first = 3;
        }
        if (count < 1 || count > MAX_ARGUMENTS || count_fields < first + count * 2) {
            answer_error(out, "The request is not a write.");
            return;
        }
        object = com_objects[slot];
        length = com_bytes_of(fields[2], bytes, COM_TEXT);
        com_wide_of(bytes, length, wide, COM_TEXT);
        if (com_id_of(object, wide, &id) != 0) {
            say_failure(out, (int) 0x80020006);
            return;
        }
        /* The arguments of the COM are in the reverse order of the call, and
         * the value is the last one of the script: the machine names the
         * first of them with `DISPID_PROPERTYPUT`. */
        for (at = 0; at < count; at++) {
            if (!com_variant_of(fields[first + at * 2], fields[first + 1 + at * 2], &arguments[count - 1 - at])) {
                int done;
                for (done = 0; done < at; done++)
                    com_variant_clear(&arguments[count - 1 - done]);
                answer_error(out, "The value is not one the bridge carries.");
                return;
            }
        }
        params.arguments = arguments;
        params.named = &named;
        params.count = (u32) count;
        params.count_named = 1;
        code = (int) com_invoke(object, id, 4 /* DISPATCH_PROPERTYPUT */, &params, 0);
        for (at = 0; at < count; at++)
            com_variant_clear(&arguments[at]);
        if (code != 0) {
            say_failure(out, code);
            return;
        }
        say(out, "ok\t0000000000000001\t\n");
        return;
    }

    if (same_text(op, "@com_call", 9) && op[9] == 0) {
        int slot;
        int id = 0;
        int length;
        int count;
        int at;
        void *object;
        com_params params;
        com_variant result;
        com_variant arguments[MAX_ARGUMENTS];
        if (count_fields < 4) {
            answer_error(out, "The request is not a call.");
            return;
        }
        slot = from_decimal(fields[1]);
        count = from_decimal(fields[3]);
        if (slot < 0 || slot >= COM_OBJECTS || !com_objects[slot]) {
            answer_error(out, "The object is not there.");
            return;
        }
        if (count < 0 || count > MAX_ARGUMENTS || count_fields < 4 + count * 2) {
            answer_error(out, "The request is not a call.");
            return;
        }
        object = com_objects[slot];
        length = com_bytes_of(fields[2], bytes, COM_TEXT);
        com_wide_of(bytes, length, wide, COM_TEXT);
        if (com_id_of(object, wide, &id) != 0) {
            say_failure(out, (int) 0x80020006);
            return;
        }
        /* The arguments of the COM are in the reverse order of the call. */
        for (at = 0; at < count; at++) {
            if (!com_variant_of(fields[4 + at * 2], fields[5 + at * 2], &arguments[count - 1 - at])) {
                int done;
                for (done = 0; done < at; done++)
                    com_variant_clear(&arguments[count - 1 - done]);
                answer_error(out, "The value is not one the bridge carries.");
                return;
            }
        }
        params.arguments = arguments;
        params.named = 0;
        params.count = (u32) count;
        params.count_named = 0;
        com_variant_init(&result);
        /* A member may be a method, a property or both: the call asks for
         * the two, the way the machine of Windows does for `obj.Member(x)`,
         * and a member that answers only the method is asked again. */
        if (com_invoke(object, id, 3 /* DISPATCH_METHOD | DISPATCH_PROPERTYGET */, &params, &result) != 0) {
            int code;
            com_variant_clear(&result);
            com_variant_init(&result);
            code = (int) com_invoke(object, id, 1 /* DISPATCH_METHOD */, &params, &result);
            if (code != 0) {
                com_variant_clear(&result);
                com_variant_init(&result);
                code = (int) com_invoke(object, id, 2 /* DISPATCH_PROPERTYGET */, &params, &result);
            }
            if (code != 0) {
                com_variant_clear(&result);
                for (at = 0; at < count; at++)
                    com_variant_clear(&arguments[at]);
                say_failure(out, code);
                return;
            }
        }
        com_answer(out, &result);
        com_variant_clear(&result);
        for (at = 0; at < count; at++)
            com_variant_clear(&arguments[at]);
        return;
    }
}

static void serve(HANDLE out, char **fields, int count_fields);

static void serve_control(HANDLE out, char **fields, int count_fields)
{
    const char *op = fields[0];
    /* A method of an object of the guest is a call: the object is its first
     * argument, and `serve` is the one that marshals the arguments. */
    if (same_text(op, "@com_method", 11) && op[11] == 0) {
        serve(out, fields, count_fields);
        return;
    }
    if (op[0] == '@' && op[1] == 'c' && op[2] == 'o' && op[3] == 'm') {
        serve_com(out, fields, count_fields);
        return;
    }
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
    /* A request is a call of a function of a library, or a call of a method
     * of an object of the guest by its place in the table of the object:
     * `@com_method \t slot \t index \t return-type \t count \t type \t value ...`.
     * The object is the first argument of the method, so the words of a
     * method are shifted by one. */
    u64 address = 0;
    const char *return_type = 0;
    int count = 0;
    int first = 4;
    int shift = 0;
    int total;
    int is_a_method = 0;
    const struct kind *returns;
    u64 words[MAX_ARGUMENTS + 1];
    const struct kind *kinds_of[MAX_ARGUMENTS + 1];
    unsigned char *dyn_allocs[MAX_ARGUMENTS + 1];
    int is_address[MAX_ARGUMENTS + 1];
    int block_length[MAX_ARGUMENTS + 1];
    int index;

    for (index = 0; index <= MAX_ARGUMENTS; index++) {
        dyn_allocs[index] = 0;
        is_address[index] = 0;
        block_length[index] = 0;
        kinds_of[index] = 0;
        words[index] = 0;
    }

    if (same_text(fields[0], "@com_method", 11) && fields[0][11] == 0) {
        int slot;
        int place;
        if (count_fields < 5) {
            answer_error(out, "The request is not a method.");
            return;
        }
        slot = from_decimal(fields[1]);
        place = from_decimal(fields[2]);
        if (slot < 0 || slot >= COM_OBJECTS || !com_objects[slot]) {
            answer_error(out, "The object is not there.");
            return;
        }
        address = (u64) (usize_t) com_table(com_objects[slot])[place];
        return_type = fields[3];
        count = from_decimal(fields[4]);
        first = 5;
        shift = 1;
        is_a_method = 1;
        words[0] = (u64) (usize_t) com_objects[slot];
    } else {
        if (count_fields < 4) {
            answer_error(out, "The request is not a call.");
            return;
        }
        return_type = fields[2];
        count = from_decimal(fields[3]);
        first = 4;
    }
    returns = kind_of(return_type);

    if (!returns) {
        answer_error(out, "Invalid return type.");
        return;
    }
    if (count > MAX_ARGUMENTS) {
        answer_error(out, "Too many arguments.");
        return;
    }
    if (count_fields < first + count * 2) {
        answer_error(out, "The request is not a call.");
        return;
    }
    if (!is_a_method) {
        HMODULE module = load_dll(fields[0]);
        if (!module) {
            answer_error(out, "Failed to load DLL.");
            return;
        }
        {
            FARPROC target = resolve_proc(module, fields[1]);
            if (!target) {
                answer_error(out, "Call to nonexistent function.");
                return;
            }
            address = (u64) (usize_t) target;
        }
    }
    {
        {
            for (index = 0; index < count; index++) {
                char base[32];
                const struct kind *kind;
                const char *type = fields[first + index * 2];
                const char *value_text = fields[first + 1 + index * 2];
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
                words[shift + index] = value;
                kinds_of[index] = kind;
            }
            total = count + shift;
#if defined(__x86_64__)
            invoke((u64) address, words, total);
            saved_last_error = GetLastError();
#else
            {
                u32 image[MAX_ARGUMENTS * 2];
                int slots = 0;
                int at;
                for (at = total - 1; at >= 0; at--) {
                    u64 word = words[at];
                    if (kinds_of[at] && kinds_of[at]->width == 8) {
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
