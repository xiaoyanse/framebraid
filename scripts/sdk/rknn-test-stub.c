/* Test-only synchronous ABI fixture. Never install as a device runtime. */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
  uint32_t index, rank, dims[16];
  char name[256];
  uint32_t elements, bytes;
  int32_t format, type;
  unsigned char unused[32];
} Attr;
typedef struct {
  uint32_t index;
  void *data;
  uint32_t bytes;
  uint8_t pass;
  int32_t type, format;
} Input;
typedef struct {
  uint8_t want_float, prealloc;
  uint32_t index;
  void *data;
  uint32_t bytes;
} Output;
_Static_assert(sizeof(Attr) == 376 && sizeof(Input) == 32 && sizeof(Output) == 24,
               "64-bit fixture layout");

static int mode(const char *value) {
  const char *s = getenv("STUB_CASE");
  return s && !strcmp(s, value);
}
static void trace(char event) { fprintf(stderr, "stub:%c\n", event); }

int rknn_init(uint64_t *ctx, void *data, uint32_t bytes, uint32_t flags, void *ext) {
  trace('I');
  if (bytes != 16 || memcmp(data, "RKNN", 4) || flags || ext || mode("init"))
    return -1;
  *ctx = 42;
  return 0;
}
int rknn_destroy(uint64_t ctx) {
  if (ctx != 42) return -1;
  trace('D');
  return 0;
}
int rknn_query(uint64_t ctx, uint32_t cmd, void *data, uint32_t size) {
  if (ctx != 42) return -1;
  if (cmd == 5 && size == 512) {
    strcpy(data, mode("runtime") ? "1.3.9" : "2.5.0");
    strcpy((char *)data + 256, mode("driver") ? "0.8.1" : "0.8.2");
    return 0;
  }
  if (cmd == 0 && size == 8) {
    uint32_t counts[] = {1, 1};
    memcpy(data, counts, size);
    return 0;
  }
  if ((cmd != 1 && cmd != 2) || size != sizeof(Attr)) return -1;
  Attr *a = data;
  *a = (Attr){.rank = 4, .dims = {1, cmd == 1 ? 3 : 4, 8, 8}};
  strcpy(a->name, cmd == 1 ? "image" : "output");
  a->elements = mode("shape") ? 0 : a->dims[1] * 64;
  a->bytes = a->elements * 4;
  return 0;
}
int rknn_inputs_set(uint64_t ctx, uint32_t count, Input *in) {
  trace('S');
  return ctx != 42 || count != 1 || !in->data || in->bytes != 768 || in->pass ||
         in->index || in->type || in->format || mode("input") ? -2 : 0;
}
int rknn_run(uint64_t ctx, void *ext) {
  trace('R');
  return ctx != 42 || ext || mode("run") ? -3 : 0;
}
static float buffer[256];
int rknn_outputs_get(uint64_t ctx, uint32_t count, Output *out, void *ext) {
  trace('G');
  if (ctx != 42 || count != 1 || !out->want_float || out->prealloc ||
      out->index || ext || mode("get")) return -4;
  for (int i = 0; i < 256; i++) buffer[i] = (float)i;
  out->data = buffer;
  out->bytes = mode("short") ? 4 : sizeof(buffer);
  return 0;
}
int rknn_outputs_release(uint64_t ctx, uint32_t count, Output *out) {
  if (ctx != 42 || count != 1 || out->data != buffer) return -1;
  trace('F');
  memset(buffer, 0, sizeof(buffer));
  return mode("release") ? -5 : 0;
}
