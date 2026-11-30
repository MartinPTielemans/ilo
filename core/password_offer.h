#ifndef BROWSER_CORE_PASSWORD_OFFER_H_
#define BROWSER_CORE_PASSWORD_OFFER_H_

#include "browser_core/public/browser_core.h"

namespace content {
class WebContents;
}

namespace browser_core {

class PasswordOffer {
 public:
  static void Prompt(content::WebContents* contents, bool show);
  static void Answer(bc_id tab, int answer, const char* username);
  static void ShowAgain(bc_id tab);
  static void WatchKey(content::WebContents* contents);

  class Moving {
   public:
    explicit Moving(bc_id tab);
    Moving(const Moving&) = delete;
    Moving& operator=(const Moving&) = delete;
    ~Moving();

   private:
    const bc_id previous_;
  };

 private:
  static void Drop(bc_id tab);
  static void Changed(bc_id tab);
  static void Report(bc_id tab);
};

}

#endif
