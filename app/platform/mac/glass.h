#pragma once

#include <stdbool.h>

#ifdef __cplusplus
extern "C" {
#endif

bool host_set_glass(void* view,
                    double left,
                    double top,
                    double width,
                    double height,
                    double radius,
                    double opacity,
                    bool light);

#ifdef __cplusplus
}
#endif
