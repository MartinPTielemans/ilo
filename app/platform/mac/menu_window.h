#pragma once

#include <stdbool.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

void host_menu_window_on_undo(bool (*undo)(void));

void host_add_menu_window(void* view,
                          bool (*pointer)(int kind, double x, double y),
                          void (*dismissed)(void),
                          bool (*choose)(const char* title));

void host_show_menu_window(void* ui_view,
                           bool in_reveal,
                           double left,
                           double top,
                           double width,
                           double height);

void host_set_menu_glass(const double* panels, size_t count, bool light);

void host_hide_menu_window(void);

void host_menu_area(void* ui_view, bool in_reveal, double* area);

bool host_menu_window_choose(const char* title);
bool host_menu_window_dismiss(void);

#ifdef __cplusplus
}
#endif
