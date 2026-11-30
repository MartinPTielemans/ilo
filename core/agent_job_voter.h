#ifndef BROWSER_CORE_AGENT_JOB_VOTER_H_
#define BROWSER_CORE_AGENT_JOB_VOTER_H_

#include <cstdint>
#include <map>
#include <optional>
#include <set>

#include "base/functional/callback_helpers.h"
#include "base/memory/weak_ptr.h"
#include "components/performance_manager/public/execution_context_priority/execution_context_priority.h"
#include "components/performance_manager/public/execution_context_priority/priority_voting_system.h"
#include "components/performance_manager/public/graph/page_node.h"

namespace browser_core {

class AgentJobVoter : public performance_manager::execution_context_priority::PriorityVoter,
                      public performance_manager::PageNodeObserver {
 public:
  static const char kReason[];

  AgentJobVoter();
  ~AgentJobVoter() override;
  AgentJobVoter(const AgentJobVoter&) = delete;
  AgentJobVoter& operator=(const AgentJobVoter&) = delete;

  static AgentJobVoter* Get();

  void JobStarted(const performance_manager::PageNode* page);
  void JobEnded(const performance_manager::PageNode* page);
  static base::ScopedClosureRunner Lift(base::WeakPtr<performance_manager::PageNode> page);

  void UserLoadStarted(const performance_manager::PageNode* page);
  void UserLoadEnded(const performance_manager::PageNode* page);

  void InitializeOnGraph(
      performance_manager::Graph* graph,
      performance_manager::execution_context_priority::VotingChannel voting_channel) override;
  void TearDownOnGraph(performance_manager::Graph* graph) override;

  void OnBeforePageNodeRemoved(const performance_manager::PageNode* page) override;

 private:
  void GiveVote(const performance_manager::PageNode* page);
  void TakeVote(const performance_manager::PageNode* page);

  performance_manager::execution_context_priority::VotingChannel voting_channel_;
  std::map<const performance_manager::PageNode*, int> working_;
  std::set<const performance_manager::PageNode*> user_loads_;
};

class UserLoad {
 public:
  UserLoad();
  ~UserLoad();
  UserLoad(const UserLoad&) = delete;
  UserLoad& operator=(const UserLoad&) = delete;

  void Started(int64_t navigation,
               base::WeakPtr<const performance_manager::PageNode> page,
               bool shown,
               bool agents);
  void Joined(base::WeakPtr<const performance_manager::PageNode> page, bool shown, bool agents);
  void Finished(int64_t navigation, bool committed);
  void Painted();
  void Stopped();
  void Closed();
  void Shown(bool shown, bool agents);

  bool counts() const { return counted_; }

 private:
  void End();
  void Update();

  static constexpr int64_t kInFlight = -1;

  int64_t navigation_ = 0;
  base::WeakPtr<const performance_manager::PageNode> page_;
  bool loading_ = false;
  bool shown_ = false;
  bool agents_ = false;
  bool counted_ = false;
};

void AddAgentJobVoter();

}

#endif
