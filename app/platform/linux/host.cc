#include "../host.h"

#include <ctype.h>
#include <errno.h>
#include <fcntl.h>
#include <langinfo.h>
#include <locale.h>
#include <spawn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

#include <functional>
#include <map>
#include <set>
#include <string>
#include <vector>

extern "C" char** environ;

namespace {

double StartedSinceBoot() {
  char stat[1024] = {};
  if (FILE* file = fopen("/proc/self/stat", "r")) {
    fread(stat, 1, sizeof(stat) - 1, file);
    fclose(file);
  }
  const char* field = strrchr(stat, ')');
  unsigned long long ticks = 0;
  if (field && sscanf(field + 2, "%*c %*d %*d %*d %*d %*d %*u %*u %*u %*u %*u %*u %*u %*d %*d %*d %*d %*d %*d %llu", &ticks) == 1) {
    return static_cast<double>(ticks) / sysconf(_SC_CLK_TCK);
  }
  return 0;
}

extern "C" unsigned g_idle_add(int (*function)(void*), void* data) __attribute__((weak));
extern "C" unsigned g_unix_fd_add_full(int priority,
                                       int fd,
                                       unsigned condition,
                                       int (*function)(int fd, unsigned condition, void* data),
                                       void* data,
                                       void (*notify)(void* data)) __attribute__((weak));
constexpr unsigned kGlibIoIn = 1;
constexpr unsigned kGlibIoPri = 2;
constexpr unsigned kGlibIoErr = 8;
constexpr int kGlibPriorityFdWatch = 200 - 10;
extern "C" unsigned g_child_watch_add(int pid,
                                      void (*function)(int pid, int status, void* data),
                                      void* data) __attribute__((weak));

extern "C" void bc_window_set_title(uint64_t window, const char* title) __attribute__((weak));
extern "C" void bc_window_activate(uint64_t window) __attribute__((weak));

void Later(std::function<void()> task) {
  if (!g_idle_add) {
    task();
    return;
  }
  g_idle_add(
      [](void* data) {
        auto* task = static_cast<std::function<void()>*>(data);
        (*task)();
        delete task;
        return 0;
      },
      new std::function<void()>(std::move(task)));
}

std::map<void*, uint64_t>& WindowIds() {
  static auto* ids = new std::map<void*, uint64_t>;
  return *ids;
}

uint64_t WindowOf(void* ui_view) {
  auto it = WindowIds().find(ui_view);
  return it == WindowIds().end() ? 0 : it->second;
}

void (*g_key_window_changed)(void* ui_view);
void (*g_became_active)(void);
void (*g_resigning_active)(void);

std::set<void*>& ActiveWindows() {
  static auto* active = new std::set<void*>;
  return *active;
}

bool g_app_active = false;

void CheckAppActive() {
  Later([] {
    const bool active = !ActiveWindows().empty();
    if (active == g_app_active) {
      return;
    }
    g_app_active = active;
    fprintf(stderr, "browser: app active %d\n", active ? 1 : 0);
    void (*changed)(void) = active ? g_became_active : g_resigning_active;
    if (changed) {
      changed();
    }
  });
}

constexpr char kDesktopId[] = APP_ID ".desktop";

std::vector<std::string> Split(const char* list, const char* fallback) {
  std::vector<std::string> parts;
  std::string all = list && *list ? list : fallback;
  for (size_t start = 0; start <= all.size();) {
    size_t end = all.find(':', start);
    end = end == std::string::npos ? all.size() : end;
    if (end > start) {
      parts.push_back(all.substr(start, end - start));
    }
    start = end + 1;
  }
  return parts;
}

std::vector<std::string> MimeappsLists() {
  const char* home = getenv("HOME");
  const std::string home_dir = home ? home : "";
  const char* config_home = getenv("XDG_CONFIG_HOME");
  const char* data_home = getenv("XDG_DATA_HOME");
  std::vector<std::string> dirs = {config_home && *config_home ? config_home
                                                               : home_dir + "/.config"};
  for (const std::string& dir : Split(getenv("XDG_CONFIG_DIRS"), "/etc/xdg")) {
    dirs.push_back(dir);
  }
  dirs.push_back((data_home && *data_home ? data_home : home_dir + "/.local/share") +
                 std::string("/applications"));
  for (const std::string& dir : Split(getenv("XDG_DATA_DIRS"), "/usr/local/share:/usr/share")) {
    dirs.push_back(dir + "/applications");
  }
  std::vector<std::string> desktops = Split(getenv("XDG_CURRENT_DESKTOP"), "");
  for (std::string& desktop : desktops) {
    for (char& c : desktop) {
      c = static_cast<char>(tolower(static_cast<unsigned char>(c)));
    }
  }
  std::vector<std::string> lists;
  for (const std::string& dir : dirs) {
    for (const std::string& desktop : desktops) {
      lists.push_back(dir + "/" + desktop + "-mimeapps.list");
    }
    lists.push_back(dir + "/mimeapps.list");
  }
  return lists;
}

std::string Trimmed(const std::string& text) {
  const size_t start = text.find_first_not_of(" \t\r\n");
  const size_t end = text.find_last_not_of(" \t\r\n");
  return start == std::string::npos ? "" : text.substr(start, end - start + 1);
}

std::string DefaultFor(const std::string& type) {
  for (const std::string& path : MimeappsLists()) {
    FILE* file = fopen(path.c_str(), "r");
    if (!file) {
      continue;
    }
    std::string found;
    bool defaults = false;
    char line[4096];
    while (found.empty() && fgets(line, sizeof(line), file)) {
      const std::string text = Trimmed(line);
      if (!text.empty() && text[0] == '[') {
        defaults = text == "[Default Applications]";
        continue;
      }
      const size_t equals = text.find('=');
      if (defaults && equals != std::string::npos && Trimmed(text.substr(0, equals)) == type) {
        const std::string apps = text.substr(equals + 1);
        found = Trimmed(apps.substr(0, apps.find(';')));
      }
    }
    fclose(file);
    if (!found.empty()) {
      return found;
    }
  }
  return "";
}

int FirstWeekday() {
  locale_t locale = newlocale(LC_TIME_MASK, "", nullptr);
  if (!locale) {
    return 1;
  }
  const auto origin = static_cast<uint32_t>(
      reinterpret_cast<uintptr_t>(nl_langinfo_l(_NL_TIME_WEEK_1STDAY, locale)));
  const int first = nl_langinfo_l(_NL_TIME_FIRST_WEEKDAY, locale)[0];
  freelocale(locale);
  return ((origin == 19971201 ? 1 : 0) + first - 1) % 7;
}

}

extern "C" {

void host_centered(double width, double height, double* x, double* y) {
  (void)width;
  (void)height;
  *x = 0;
  *y = 0;
}

void host_show_launch_window(const char* profile_dir, double x, double y, double width, double height,
                             bool maximized, double picture_width, double picture_height,
                             double foot_top, bool right) {}

void host_close_launch_window(void) {}

bool host_save_launch_picture(void* ui_view, const char* profile_dir, double width, bool right) {
  return false;
}

void* host_ui_view(void) {
  return nullptr;
}

void host_watch_fd(int fd, void (*ready)(void)) {
  if (!g_unix_fd_add_full) {
    return;
  }
  g_unix_fd_add_full(
      kGlibPriorityFdWatch, fd, kGlibIoIn,
      [](int, unsigned, void* ready) {
        reinterpret_cast<void (*)(void)>(ready)();
        return 1;
      },
      reinterpret_cast<void*>(ready), nullptr);
}

void host_show_window(void* ui_view) {}
void host_hold_window(void* ui_view) {}

void host_set_first_run_frame(double width, double height, double radius, uint64_t frame) {}

void host_window_opened(void* ui_view, uint64_t window) {
  WindowIds()[ui_view] = window;
}

void host_window_active(void* ui_view, bool active, bool whole_window) {
  if (active && g_key_window_changed) {
    Later([ui_view] { g_key_window_changed(ui_view); });
  }
  if (!whole_window) {
    return;
  }
  if (active) {
    ActiveWindows().insert(ui_view);
  } else {
    ActiveWindows().erase(ui_view);
  }
  CheckAppActive();
}

void host_capture_name(char* name, size_t capacity) {
  const time_t now = time(nullptr);
  tm local{};
  localtime_r(&now, &local);
  if (!strftime(name, capacity, "Capture %Y-%m-%d at %H.%M.%S.png", &local) && capacity) {
    name[0] = 0;
  }
}

bool host_pointer(double*, double*) {
  return false;
}

void host_watch_finished_launching(void (*finished)(void)) {
  finished();
}

void host_set_window_title(void* ui_view, const char* title) {
  if (const uint64_t window = WindowOf(ui_view); window && bc_window_set_title) {
    bc_window_set_title(window, title);
  }
}

void host_set_window_light(void* ui_view, bool light) {}

bool host_has_window_material(void) { return false; }

void host_set_app_appearance(int appearance) {}

void host_activate(void* ui_view) {
  if (const uint64_t window = WindowOf(ui_view); window && bc_window_activate) {
    bc_window_activate(window);
  }
}

void host_set_window_little(void* ui_view, bool grows) {}
void host_grow_little_window(void* ui_view) {}

void host_set_window_shown(void* ui_view, bool shown) {}
bool host_window_shown(void* ui_view) {
  return true;
}
void host_add_dock_items(int (*little)(void), void (*chosen)(int item)) {}

void host_set_little_status_item(void (*clicked)(void)) {}

void host_set_little_task(const char* title, const char* arguments) {}

void host_watch_key_window(void (*changed)(void* ui_view)) {
  g_key_window_changed = changed;
}

void host_watch_full_screen(void (*changed)(void* ui_view, bool entered)) {}

void host_watch_swipes(bool (*swiped)(void* ui_view, double x, double y, bool back)) {}
bool host_after_menus(void (*apply)(void)) { return false; }

void host_watch_resigning_active(void (*resigning)(void)) {
  g_resigning_active = resigning;
}

void host_watch_active(void (*became_active)(void)) {
  g_became_active = became_active;
}

bool host_app_active(void) {
  return g_app_active;
}

bool host_is_default_browser(void) {
  return DefaultFor("x-scheme-handler/http") == kDesktopId &&
         DefaultFor("x-scheme-handler/https") == kDesktopId;
}

void host_make_default_browser(void (*answered)(void)) {
  const char* argv[] = {"xdg-settings", "set", "default-web-browser", kDesktopId, nullptr};
  pid_t pid = 0;
  if (!g_child_watch_add ||
      posix_spawnp(&pid, argv[0], nullptr, nullptr, const_cast<char**>(argv), environ) != 0) {
    Later([answered] { answered(); });
    return;
  }
  g_child_watch_add(
      pid, [](int, int, void* answered) { reinterpret_cast<void (*)(void)>(answered)(); },
      reinterpret_cast<void*>(answered));
}

double host_since_launch(void) {
  timespec now{};
  clock_gettime(CLOCK_BOOTTIME, &now);
  return (now.tv_sec + now.tv_nsec / 1e9 - StartedSinceBoot()) * 1000;
}

void host_window_closed(void* ui_view) {
  WindowIds().erase(ui_view);
  if (ActiveWindows().erase(ui_view)) {
    CheckAppActive();
  }
}

void host_hold_keys(void) {}

void host_release_held_keys(void) {}

void host_copy(const char* text) {}

bool host_key_repeated(void) {
  return false;
}

size_t host_paste(char* text, size_t capacity) {
  if (capacity) {
    text[0] = 0;
  }
  return 0;
}

void host_copy_png(const uint8_t* png, size_t size) {}

bool host_desktop_picture(void* context,
                          void (*png)(void* context, const uint8_t* data, size_t size)) {
  return false;
}

void host_save_png(void* ui_view, const uint8_t* png, size_t size) {}

void host_share_png(const uint8_t* png, size_t size, void* view, double x, double y, double width, double height, bool messages) {}

void host_watch_memory_pressure(void (*pressed)(void)) {
  static bool watching;
  if (watching || !g_unix_fd_add_full) {
    return;
  }
  const int fd = open("/proc/pressure/memory", O_RDWR | O_NONBLOCK | O_CLOEXEC);
  if (fd < 0) {
    return;
  }
  const char trigger[] = "some 150000 2000000";
  if (write(fd, trigger, sizeof trigger) < 0) {
    close(fd);
    return;
  }
  watching = true;
  g_unix_fd_add_full(
      kGlibPriorityFdWatch, fd, kGlibIoPri | kGlibIoErr,
      [](int, unsigned condition, void* pressed) {
        if (condition & kGlibIoErr) {
          return 0;
        }
        reinterpret_cast<void (*)(void)>(pressed)();
        return 1;
      },
      reinterpret_cast<void*>(pressed), nullptr);
}

void host_focus(void* view) {}

int host_ask(const char* message, const char* detail, const char* const* buttons, size_t count,
             bool returns) {
  return -1;
}

bool host_close_other_window(void) {
  return false;
}

void host_detent(void) {}

extern "C" void* g_file_new_for_path(const char* path) __attribute__((weak));
extern "C" int g_file_trash(void* file, void* cancellable, void** error) __attribute__((weak));
extern "C" void g_object_unref(void* object) __attribute__((weak));
extern "C" void g_error_free(void* error) __attribute__((weak));

bool host_trash(const char* path) {
  if (g_file_trash) {
    void* file = g_file_new_for_path(path);
    void* error = nullptr;
    bool trashed = g_file_trash(file, nullptr, &error);
    if (error) {
      g_error_free(error);
    }
    g_object_unref(file);
    if (trashed) {
      return true;
    }
  }
  return access(path, F_OK) != 0 && errno == ENOENT;
}

void* host_video_open(const char*, int) {
  return nullptr;
}

bool host_video_frame(void*, uint8_t*) {
  return false;
}

void host_video_close(void*) {}

bool host_copy_secret(const char* text, uint32_t seconds) {
  return false;
}

void host_forget_secret(void) {}

void host_open_elsewhere(const char* url) {}

void host_open_full_disk_access(void) {}

void host_share(void* ui_view, double x, double y, double width, double height, const char* url, const char* title) {}

void host_share_services(const char* url, void (*each)(void* context, const char* name), void* context) {}

void host_share_with(const char* url, const char* title, size_t index) {}

void host_day_starts(double starts[4]) {
  const time_t now = time(nullptr);
  tm today{};
  localtime_r(&now, &today);
  today.tm_hour = today.tm_min = today.tm_sec = 0;
  today.tm_isdst = -1;
  tm yesterday = today;
  yesterday.tm_mday -= 1;
  const int first_day = FirstWeekday();
  tm week = today;
  week.tm_mday -= (today.tm_wday - first_day + 7) % 7;
  tm last_week = week;
  last_week.tm_mday -= 7;
  starts[0] = mktime(&today) * 1000.0;
  starts[1] = mktime(&yesterday) * 1000.0;
  starts[2] = mktime(&week) * 1000.0;
  starts[3] = mktime(&last_week) * 1000.0;
}

bool host_choose(const char* title) {
  return false;
}

void* host_browser_window(size_t index) {
  return nullptr;
}

}
