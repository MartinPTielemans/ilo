#ifndef BROWSER_CORE_MOJO_ONCE_FOR_TESTING_H_
#define BROWSER_CORE_MOJO_ONCE_FOR_TESTING_H_

#include "mojo/core/embedder/embedder.h"

namespace browser_core {

inline void StartMojoOnceForTesting() {
  static const bool started = (mojo::core::Init(), true);
  (void)started;
}

}

#endif
