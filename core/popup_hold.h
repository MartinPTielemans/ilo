#ifndef BROWSER_CORE_POPUP_HOLD_H_
#define BROWSER_CORE_POPUP_HOLD_H_

#include "base/functional/callback.h"

namespace browser_core {

struct PopupOpen {
  bool page_made = false;
  bool in_front = false;
  bool agent = false;
  bool judged = false;
  bool filtering = false;
};

bool HoldsPopup(const PopupOpen& open);

class PopupHold {
 public:
  PopupHold();
  PopupHold(const PopupHold&) = delete;
  PopupHold& operator=(const PopupHold&) = delete;
  ~PopupHold();

  void Hold();
  void Asking();
  void Decided(bool closes);
  void Ended();
  void OpenerGone();

  bool Report(base::OnceClosure report);

  bool holding() const { return held_ && !answered_; }

 private:
  bool held_ = false;
  bool asking_ = false;
  bool answered_ = false;
  bool closes_ = false;
  base::OnceClosure report_;
};

}

#endif
