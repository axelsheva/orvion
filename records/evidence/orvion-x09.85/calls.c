// Перехват вызовов журнала на macOS: strace там нет, а dtrace нужны права администратора.
// cc -dynamiclib -o calls.dylib calls.c; DYLD_INSERT_LIBRARIES=calls.dylib CALLS=<файл трассы> <программа>
// Видит только пути внутри каталога CALLS_IN. KILL_AT=вызов:файл:N — прервать процесс перед N-м вызовом этого вида с этим файлом.
// FAIL_AT=вызов:файл:N:errno — вернуть ошибку вместо N-го вызова. FULL_AT=вызов:файл:N — перед ним занять весь диск файлом FULL_FILE. WEAK=1 — подменить F_FULLFSYNC на fsync, намеренная ошибка.
// Счёт идёт по файлу, а не по всем вызовам: заготовку части пишет другой поток, и общий счёт зависел бы от случая.
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/param.h>
#include <unistd.h>

static int out = -1;
static const char *inside;
static char counted[64][128];
static int counts[64];
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;

__attribute__((constructor)) static void start(void) {
  inside = getenv("CALLS_IN");
  const char *path = getenv("CALLS");
  if (path && inside) out = open(path, O_WRONLY | O_CREAT | O_TRUNC | O_APPEND | O_CLOEXEC, 0600);
}

// key — «вызов:файл».
static int is_at(const char *name, const char *key, int n, int *code) {
  const char *text = getenv(name);
  size_t size = strlen(key);
  int number, value = 0;
  if (!text || strncmp(text, key, size) || sscanf(text + size, ":%d:%d", &number, &value) < 1) return 0;
  if (code) *code = value;
  return number == n;
}

static void fill_disk(void) {
  static char bytes[1 << 20];
  int fd = open(getenv("FULL_FILE"), O_WRONLY | O_CREAT, 0600);
  if (fd < 0) abort();
  memset(bytes, 1, sizeof bytes);
  for (size_t size = sizeof bytes; size >= 4096; size /= 256)
    while (write(fd, bytes, size) > 0) {}
  if (errno != ENOSPC) abort();
  fcntl(fd, F_FULLFSYNC);
  close(fd);
}

// 1 — вызов делать нельзя, errno уже стоит.
static int seen(const char *call, const char *path, const char *more) {
  if (out < 0 || !path || strncmp(path, inside, strlen(inside))) return 0;
  int i = 0, code = 0;
  char key[sizeof counted[0]];
  snprintf(key, sizeof key, "%s:%s", call, strrchr(path, '/') + 1);
  pthread_mutex_lock(&lock);
  while (counted[i][0] && strcmp(counted[i], key))
    if (++i == sizeof counts / sizeof *counts) abort();
  strlcpy(counted[i], key, sizeof counted[i]);
  int n = ++counts[i], fails = is_at("FAIL_AT", key, n, &code);
  char line[2 * MAXPATHLEN + 128];
  int size = snprintf(line, sizeof line, "%s\t%s\t%s\t%s%s\n", call, path, more, pthread_main_np() ? "main" : "spare", fails ? "\tINJECTED" : "");
  write(out, line, size);
  if (is_at("KILL_AT", key, n, NULL)) {
    kill(getpid(), SIGKILL);
    for (;;) pause(); // Замок держат до конца: другой поток не должен успеть сделать вызов.
  }
  if (is_at("FULL_AT", key, n, NULL)) fill_disk();
  pthread_mutex_unlock(&lock);
  if (fails) errno = code;
  return fails;
}

static const char *path_of(int fd, char *buffer) { return fcntl(fd, F_GETPATH, buffer) == -1 ? NULL : buffer; }

static int my_open(const char *path, int flags, ...) {
  va_list list; va_start(list, flags); int mode = flags & O_CREAT ? va_arg(list, int) : 0; va_end(list);
  if (flags & O_CREAT && seen("create", path, "")) return -1;
  return open(path, flags, mode);
}
static ssize_t my_write(int fd, const void *bytes, size_t size) {
  char path[MAXPATHLEN], more[32]; snprintf(more, sizeof more, "%zu", size);
  return seen("write", path_of(fd, path), more) ? -1 : write(fd, bytes, size);
}
static int my_fsync(int fd) {
  char path[MAXPATHLEN];
  return seen("fsync", path_of(fd, path), "") ? -1 : fsync(fd);
}
static int my_fcntl(int fd, int command, ...) {
  va_list list; va_start(list, command); void *value = va_arg(list, void *); va_end(list);
  if (command == F_FULLFSYNC) {
    char path[MAXPATHLEN];
    if (getenv("WEAK")) return my_fsync(fd);
    if (seen("fullfsync", path_of(fd, path), "")) return -1;
  }
  return fcntl(fd, command, value);
}
static int my_rename(const char *from, const char *to) { return seen("rename", from, to) ? -1 : rename(from, to); }
static int my_unlink(const char *path) { return seen("unlink", path, "") ? -1 : unlink(path); }

#define REPLACE(mine, theirs) \
  __attribute__((used, section("__DATA,__interpose"))) static const struct { const void *a, *b; } pair_##theirs = {(const void *)mine, (const void *)theirs}
REPLACE(my_open, open);
REPLACE(my_write, write);
REPLACE(my_fsync, fsync);
REPLACE(my_fcntl, fcntl);
REPLACE(my_rename, rename);
REPLACE(my_unlink, unlink);
