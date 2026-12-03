#ifndef BROWSER_CORE_PAGE_DIALOG_H_
#define BROWSER_CORE_PAGE_DIALOG_H_

#include <string>

#include "base/functional/callback.h"
#include "browser_core/public/browser_core.h"

namespace browser_core {

class PageDialog {
 public:
  struct Words {
    int kind = BC_DIALOG_ALERT;
    std::string title;
    std::string message;
    std::string text;
    std::string accept;
    std::string cancel;
    std::string check;
    std::string username;
    std::string password;
  };

  struct Reply {
    bool accept = false;
    std::u16string text;
    std::u16string password;
    bool checked = false;
  };

  using Answered = base::OnceCallback<void(const Reply& reply)>;

  static bc_id Ask(bc_id tab, Words words, Answered answered);
  static void Withdraw(bc_id dialog);
  static void Answer(bc_id tab, bc_id dialog, Reply reply);
  static bool Up(bc_id tab);
  static bool Unanswered(bc_id dialog);

 private:
  static void Changed(bc_id tab);
  static void Report(bc_id tab);
};

}

#endif
