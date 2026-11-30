#include "browser_core/agent_close.h"

#include <map>
#include <memory>

#include "base/functional/bind.h"
#include "base/logging.h"
#include "base/no_destructor.h"
#include "base/process/kill.h"
#include "base/task/single_thread_task_runner.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "browser_core/agent_close_rule.h"
#include "browser_core/agent_session.h"
#include "browser_core/handed.h"
#include "browser_core/host.h"
#include "browser_core/space.h"
#include "browser_core/tab.h"
#include "browser_core/window.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/web_contents_observer.h"

namespace browser_core {

namespace {

constexpr base::TimeDelta kAnswerWithin = base::Seconds(2);

int AnswerOf(AgentCloseAsk::Answer answer) {
  switch (answer) {
    case AgentCloseAsk::Answer::kClosed:
      return BC_AGENT_CLOSED;
    case AgentCloseAsk::Answer::kAsks:
      return BC_AGENT_CLOSE_ASKS;
    case AgentCloseAsk::Answer::kStays:
      return BC_AGENT_CLOSE_REFUSED;
  }
}

void Answer(bc_id tab, int answer) {
  LOG(ERROR) << "browser: agent close " << tab << " answered " << answer;
  if (Host().agent_close_answered) {
    Host().agent_close_answered(Host().context, tab, answer);
  }
}

class AgentClose : public content::WebContentsObserver {
 public:
  AgentClose(bc_id tab, content::WebContents* contents);
  AgentClose(const AgentClose&) = delete;
  AgentClose& operator=(const AgentClose&) = delete;
  ~AgentClose() override = default;

 private:
  void Do(AgentCloseAsk::Step step);
  static void CloseNow(bc_id tab);

  void BeforeUnloadFired(bool proceed) override;
  void PrimaryPageChanged(content::Page& page) override;
  void PrimaryMainFrameRenderProcessGone(base::TerminationStatus status) override;
  void WebContentsDestroyed() override;

  const bc_id tab_;
  AgentCloseAsk ask_;
  base::OneShotTimer deadline_;
};

std::map<bc_id, std::unique_ptr<AgentClose>>& Asking() {
  static base::NoDestructor<std::map<bc_id, std::unique_ptr<AgentClose>>> asking;
  return *asking;
}

AgentClose::AgentClose(bc_id tab, content::WebContents* contents)
    : content::WebContentsObserver(contents), tab_(tab) {
  deadline_.Start(FROM_HERE, kAnswerWithin,
                  base::BindOnce([](AgentClose* close) { close->Do(close->ask_.TimedOut()); },
                                 base::Unretained(this)));
}

void AgentClose::Do(AgentCloseAsk::Step step) {
  if (step.close) {
    base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
        FROM_HERE, base::BindOnce(&AgentClose::CloseNow, tab_));
  }
  if (!step.answer) {
    return;
  }
  const bc_id tab = tab_;
  const int answer = AnswerOf(*step.answer);
  base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(FROM_HERE,
                                                              base::BindOnce(&Answer, tab, answer));
  Asking().erase(tab);
}

void AgentClose::CloseNow(bc_id tab) {
  auto asking = Asking().find(tab);
  if (asking == Asking().end()) {
    return;
  }
  AgentClose* close = asking->second.get();
  const Space* space = Space::Holding(tab);
  const bool users = IsHeld(tab) || !space || !space->agent() || space->IsPinned(tab);
  AgentCloseAsk::Step step = close->ask_.Closing(users);
  if (!step.close) {
    close->Do(step);
    return;
  }
  LOG(ERROR) << "browser: agent close " << tab << " closes without its handlers";
  Window::CloseTab(tab, true);
  asking = Asking().find(tab);
  if (asking != Asking().end()) {
    close = asking->second.get();
    close->Do(close->ask_.StillThere());
  }
}

void AgentClose::BeforeUnloadFired(bool proceed) {
  Do(ask_.PageAnswered(proceed));
}

void AgentClose::PrimaryPageChanged(content::Page& page) {
  Do(ask_.Navigated());
}

void AgentClose::PrimaryMainFrameRenderProcessGone(base::TerminationStatus status) {
  Do(ask_.RendererGone());
}

void AgentClose::WebContentsDestroyed() {
  const Tab* tab = Tab::Get(tab_);
  Do(ask_.PageGone(tab && tab->unloading()));
}

}

int AgentCloseTab(bc_id tab, bool discard) {
  if (Asking().contains(tab) && !discard) {
    return BC_AGENT_CLOSE_PENDING;
  }
  const Tab* closing = Tab::Get(tab);
  content::WebContents* contents = closing ? closing->web_contents() : nullptr;
  if (discard || !contents || !closing->AsksBeforeLeaving()) {
    Window::CloseTab(tab, true);
    return Tab::FromId(tab) ? BC_AGENT_CLOSE_REFUSED : BC_AGENT_CLOSED;
  }
  LOG(ERROR) << "browser: agent close " << tab << " asks its page";
  Asking()[tab] = std::make_unique<AgentClose>(tab, contents);
  contents->DispatchBeforeUnload(true);
  return BC_AGENT_CLOSE_PENDING;
}

int AgentArchiveTab(const std::string& agent, bc_id tab, bool discard) {
  const Tab* closing = Tab::Get(tab);
  const handed::Mark* mark = handed::Of(tab);
  const AgentArchive archive{
      .handed = closing && mark && Space::AgentMayAct(agent, tab),
      .held = IsHeld(tab),
      .pinned = mark && (mark->pin || mark->tile),
      .asks = closing && closing->AsksBeforeLeaving(),
      .discard = discard,
  };
  switch (archive.What()) {
    case AgentArchive::Does::kRefused:
      return BC_AGENT_CLOSE_REFUSED;
    case AgentArchive::Does::kPinned:
      return BC_AGENT_CLOSE_PINNED;
    case AgentArchive::Does::kAsks:
      return BC_AGENT_CLOSE_ASKS;
    case AgentArchive::Does::kArchives:
      break;
  }
  const bool returned = handed::Return(tab, false);
  if (returned) {
    Window::CloseTab(tab, true);
  }
  switch (AgentArchive::After(returned, returned && !Tab::FromId(tab))) {
    case AgentArchive::Came::kStaysHanded:
      return BC_AGENT_CLOSE_REFUSED;
    case AgentArchive::Came::kReturned:
      return BC_AGENT_CLOSE_RETURNED;
    case AgentArchive::Came::kArchived:
      return BC_AGENT_CLOSED;
  }
}

}
