// Runs the same random edits through two builds of Scintilla.dll and stops at
// the first difference. Used to check changes to the editing engine.
//   gcc -O1 -o engine.exe tests/engine.c -luser32
//   engine.exe original.dll changed.dll Lexilla.dll [seed] [steps]
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef LRESULT (*Direct)(LRESULT, UINT, WPARAM, LPARAM);
typedef struct { Direct f; LRESULT p; HWND h; } Ed;
static unsigned long long state;
static unsigned rnd(unsigned n) { state = state * 6364136223846793005ull + 1442695040888963407ull; return n ? (unsigned)(state >> 33) % n : 0; }
static LRESULT S(Ed e, UINT m, WPARAM a, LPARAM b) { return e.f(e.p, m, a, b); }
static HWND host;
static Ed open_editor(const char *dll, const char *name) {
	HMODULE m = LoadLibraryA(dll);
	if (!m) { printf("cannot load %s\n", dll); exit(2); }
	// Each build registers its own window class for its own module.
	Ed e; e.h = CreateWindowExA(0, name, "", WS_CHILD, 0, 0, 900, 700, host, 0, m, 0);
	if (!e.h) { printf("no window from %s\n", dll); exit(2); }
	e.f = (Direct)SendMessageA(e.h, 2184, 0, 0); e.p = SendMessageA(e.h, 2185, 0, 0);
	S(e, 2037, 65001, 0);
	return e;
}
// Windows allows one window class of each name, so rename those in a copy.
static void renamed(const char *from, const char *to) {
	FILE *f = fopen(from, "rb"); if (!f) { printf("cannot open %s\n", from); exit(2); }
	fseek(f, 0, SEEK_END); long n = ftell(f); rewind(f); char *b = malloc(n); if (fread(b, 1, n, f) != (size_t)n) exit(2); fclose(f);
	const wchar_t *names[] = {L"Scintilla", L"ListBoxX", L"CallTip"};
	for (int k = 0; k < 3; k++) { size_t len = (wcslen(names[k]) + 1) * 2; for (long i = 0; i + (long)len <= n; i++) if (!memcmp(b + i, names[k], len)) b[i] = 'Q'; }
	f = fopen(to, "wb"); if (!f || fwrite(b, 1, n, f) != (size_t)n) { printf("cannot write %s\n", to); exit(2); } fclose(f);
}
static void fail(const char *what, long long step, LRESULT a, LRESULT b) { printf("DIFFERENT: %s at step %lld: %lld and %lld\n", what, step, (long long)a, (long long)b); exit(1); }
static void same(Ed *e, UINT m, WPARAM a, LPARAM b, const char *what, long long step) { LRESULT x = S(e[0], m, a, b), y = S(e[1], m, a, b); if (x != y) fail(what, step, x, y); }
static void whole(Ed *e, long long step) {
	same(e, 2006, 0, 0, "length", step); same(e, 2154, 0, 0, "lines", step); same(e, 2174, 0, 0, "can undo", step); same(e, 2016, 0, 0, "can redo", step);
	size_t n = S(e[0], 2006, 0, 0), lines = S(e[0], 2154, 0, 0);
	if (n && memcmp((char *)S(e[0], 2520, 0, 0), (char *)S(e[1], 2520, 0, 0), n + 1)) fail("text", step, 0, 0);
	for (size_t i = 0; i <= lines; i += 1 + lines / 4000) { same(e, 2167, i, 0, "line start", step); same(e, 2223, i, 0, "fold level", step); same(e, 2046, i, 0, "markers", step); }
	for (int i = 0; i < 3000; i++) { size_t p = rnd(n + 1); same(e, 2010, p, 0, "style", step); same(e, 2007, p, 0, "character", step); same(e, 2506, p, 0, "indicators", step); same(e, 2166, p, 0, "line of position", step); }
}
int main(int c, char **v) {
	state = c > 4 ? strtoull(v[4], 0, 10) : 1; long long steps = c > 5 ? atoll(v[5]) : 3000;
	host = CreateWindowA("STATIC", "", WS_POPUP, 0, 0, 900, 700, 0, 0, 0, 0);
	Ed e[2], other[2]; char copy[64]; sprintf(copy, "./engine-copy-%lu.dll", GetCurrentProcessId()); renamed(v[1], copy);
	for (int i = 0; i < 2; i++) { const char *dll = i ? v[2] : copy, *name = i ? "Scintilla" : "Qcintilla"; e[i] = open_editor(dll, name); other[i] = open_editor(dll, name); }
	if (e[0].f == e[1].f) { printf("both windows use the same engine\n"); return 2; }
	void *(*make)(const char *) = (void *)GetProcAddress(LoadLibraryA(v[3]), "CreateLexer");
	int lexed = state % 2, big = state % 3 == 0;
	for (int i = 0; i < 2; i++) { if (lexed) S(e[i], 4033, 0, (LPARAM)make("cpp")); if (big) { LRESULT d = S(e[i], 2375, 5000000, 1); S(e[i], 2358, 0, d); S(e[i], 2377, 0, d); S(e[i], 2037, 65001, 0); } S(e[i], 2780, lexed ? 3 : 0, 0); }
	static char text[6000000]; const char *bits[] = {"a", "word ", "\n", "\r\n", "\r", "{", "}\n", "\xc3\xa9", "\xf0\x9f\x98\x80", "// note\n", "\"text\"", "\t", "\xff", "0123456789abcdef0123456789abcdef"};
	size_t built = 0; while (built < sizeof text - 64) { const char *b = bits[rnd(14)]; size_t n = strlen(b); memcpy(text + built, b, n); built += n; }
	size_t most = 0;
	for (long long step = 0; step < steps; step++) {
		size_t n = S(e[0], 2006, 0, 0); unsigned k = rnd(100); if (n > most) most = n;
		size_t at = rnd(4) ? rnd(n + 1) : rnd(2) ? 0 : n;
		if (k < 45) { size_t len = rnd(60) == 0 ? rnd(2500000) : rnd(8) == 0 ? rnd(20000) : rnd(40), from = rnd(built - len); for (int i = 0; i < 2; i++) { S(e[i], 2160, at, at); S(e[i], 2001, len, (LPARAM)(text + from)); } }
		else if (k < 65) { size_t len = rnd(80) == 0 ? rnd(n + 1) : rnd(200); if (at + len > n) len = n - at; for (int i = 0; i < 2; i++) S(e[i], 2645, at, len); }
		else if (k < 77) { int t = 1 + rnd(5); for (int i = 0; i < 2; i++) for (int j = 0; j < t; j++) S(e[i], 2176, 0, 0); }
		else if (k < 85) { int t = 1 + rnd(5); for (int i = 0; i < 2; i++) for (int j = 0; j < t; j++) S(e[i], 2011, 0, 0); }
		else if (k < 89) { size_t line = rnd(S(e[0], 2154, 0, 0)); int mark = rnd(20); for (int i = 0; i < 2; i++) S(e[i], 2043, line, mark); }
		else if (k < 92) { size_t len = rnd(500); if (at + len > n) len = n - at; int ind = 8 + rnd(6); for (int i = 0; i < 2; i++) { S(e[i], 2500, ind, 0); S(e[i], 2504, at, len); } }
		else if (k < 94 && lexed) { size_t to = at + 20000 < n ? at + 20000 : n; for (int i = 0; i < 2; i++) S(e[i], 4003, at, to); }
		else if (k < 97) { int id = rnd(256), what = rnd(5), val = rnd(0xffffff); UINT m[] = {2051, 2052, 2053, 2054, 2055}; if (what == 4) val = 6 + val % 30; else if (what > 1) val &= 1; for (int i = 0; i < 2; i++) S(e[i], m[what], id, val); }
		else if (k == 97) for (int i = 0; i < 2; i++) S(e[i], 2050, 0, 0);
		else if (k == 98) { int key = 65 + rnd(26); for (int i = 0; i < 2; i++) S(e[i], 2070, key | 2 << 16, 2300); }
		else { char ch[2] = {(char)(1 + rnd(30)), 0}; for (int i = 0; i < 2; i++) S(e[i], 2665, (WPARAM)ch, (LPARAM)"XX"); }
		same(e, 2006, 0, 0, "length", step); same(e, 2154, 0, 0, "lines", step);
		if (step % 40 == 0) whole(e, step);
		if (step % 200 == 0) {
			for (int id = 0; id < 256; id++) for (int q = 0; q < 2; q++) { Ed *t = q ? other : e; same(t, 2481, id, 0, "text colour", step); same(t, 2482, id, 0, "background", step); same(t, 2483, id, 0, "bold", step); same(t, 2485, id, 0, "size", step); }
			for (int ch = 1; ch < 32; ch++) for (int q = 0; q < 2; q++) { char s[2] = {(char)ch, 0}, a[64] = "", b[64] = ""; Ed *t = q ? other : e; S(t[0], 2666, (WPARAM)s, (LPARAM)a); S(t[1], 2666, (WPARAM)s, (LPARAM)b); if (strcmp(a, b)) fail("control character", step, ch, q); }
			for (int i = 0; i < 2; i++) { S(e[i], 2013, 0, 0); S(e[i], 2160, 0, 200); }
			same(e, 2276, 33, (LPARAM) "Width 123", "text width", step);
		}
	}
	whole(e, steps); for (int i = 0; i < 2; i++) S(e[i], 2004, 0, 0); whole(e, steps);
	for (int i = 0; i < 2; i++) S(e[i], 2176, 0, 0);
	whole(e, steps);
	printf("same after %lld steps, largest text %zu bytes%s%s\n", steps, most, lexed ? ", highlighted" : "", big ? ", large document" : "");
	return 0;
}
