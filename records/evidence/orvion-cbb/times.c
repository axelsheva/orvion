// Диагностика orvion-cbb: сколько шёл каждый вызов журнала на macOS и в каком потоке.
// cc -O1 -dynamiclib -o times.dylib times.c; DYLD_INSERT_LIBRARIES=times.dylib TIMES=<файл> journal measure …
// Строка: начало в мкс, длительность в мкс, поток, вызов, файл. Вызовы не меняет.
#include <fcntl.h>
#include <pthread.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/param.h>
#include <time.h>
#include <unistd.h>

static int out = -1;
__attribute__((constructor)) static void start(void) {
  const char *path = getenv("TIMES");
  if (path) out = open(path, O_WRONLY | O_CREAT | O_TRUNC | O_APPEND | O_CLOEXEC, 0600);
}
static unsigned long long now(void) { return clock_gettime_nsec_np(CLOCK_UPTIME_RAW) / 1000; }
static void note(unsigned long long from, const char *call, const char *path) {
  char line[256];
  const char *name = strrchr(path, '/');
  int size = snprintf(line, sizeof line, "%llu %llu %s %s %.60s\n", from, now() - from, pthread_main_np() ? "main" : "spare", call, name ? name + 1 : path);
  if (out >= 0) write(out, line, size);
}
static ssize_t my_write(int fd, const void *bytes, size_t size) {
  char path[MAXPATHLEN];
  if (fd < 3 || fcntl(fd, F_GETPATH, path) == -1) return write(fd, bytes, size);
  unsigned long long from = now();
  ssize_t done = write(fd, bytes, size);
  note(from, "write", path);
  return done;
}
static int my_fcntl(int fd, int command, ...) {
  va_list list; va_start(list, command); void *value = va_arg(list, void *); va_end(list);
  char path[MAXPATHLEN];
  if (command != F_FULLFSYNC || fcntl(fd, F_GETPATH, path) == -1) return fcntl(fd, command, value);
  unsigned long long from = now();
  int done = fcntl(fd, command, value);
  note(from, "fullfsync", path);
  return done;
}
static int my_rename(const char *old, const char *new) {
  unsigned long long from = now();
  int done = rename(old, new);
  note(from, "rename", new);
  return done;
}
#define REPLACE(mine, theirs) \
  __attribute__((used, section("__DATA,__interpose"))) static const struct { const void *a, *b; } pair_##theirs = {(const void *)mine, (const void *)theirs}
REPLACE(my_write, write);
REPLACE(my_fcntl, fcntl);
REPLACE(my_rename, rename);
