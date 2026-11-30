#include "browser_core/agent_file_field.h"

#include <map>
#include <utility>

#include "base/files/file_path.h"
#include "base/files/file_util.h"
#include "base/functional/bind.h"
#include "base/logging.h"
#include "base/memory/ptr_util.h"
#include "base/no_destructor.h"
#include "base/task/single_thread_task_runner.h"
#include "base/task/thread_pool.h"
#include "browser_core/agent_page.h"
#include "browser_core/agent_permissions.h"
#include "browser_core/agent_session.h"
#include "browser_core/held_files_rule.h"
#include "browser_core/host.h"
#include "browser_core/platform/file_dialog.h"
#include "browser_core/space.h"
#include "browser_core/tab.h"
#include "browser_core/window.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/web_contents.h"
#include "net/base/mime_util.h"
#include "ui/shell_dialogs/select_file_policy.h"
#include "ui/shell_dialogs/selected_file_info.h"
#include "ui/views/widget/widget.h"

namespace browser_core {

namespace {

std::map<bc_id, std::unique_ptr<AgentFileField>>& Fields() {
  static base::NoDestructor<std::map<bc_id, std::unique_ptr<AgentFileField>>> fields;
  return *fields;
}

bc_id g_next_field = 1;

const Space::Agent* AgentOf(bc_id tab) {
  const Space* space = Space::Holding(tab);
  return space && space->agent() ? &*space->agent() : nullptr;
}

bool IsAgents(bc_id tab, const std::string& agent) {
  const Space::Agent* now = AgentOf(tab);
  return now && now->id == agent;
}

bool AnyFolder(const std::vector<std::string>& files) {
  for (const std::string& file : files) {
    if (base::DirectoryExists(base::FilePath::FromUTF8Unsafe(file))) {
      return true;
    }
  }
  return false;
}

std::unique_ptr<ui::SelectFileDialog::FileTypeInfo> TypesOf(
    const std::vector<std::string>& accepts) {
  std::vector<base::FilePath::StringType> extensions;
  for (const std::string& type : accepts) {
    if (type.starts_with('.')) {
      extensions.push_back(base::FilePath::FromUTF8Unsafe(type.substr(1)).value());
    } else {
      net::GetExtensionsForMimeType(type, &extensions);
    }
  }
  if (extensions.empty()) {
    return nullptr;
  }
  auto types = std::make_unique<ui::SelectFileDialog::FileTypeInfo>();
  types->extensions.push_back(std::move(extensions));
  types->include_all_files = true;
  types->allowed_paths = ui::SelectFileDialog::FileTypeInfo::NATIVE_PATH;
  return types;
}

std::string PathOf(const ui::SelectedFileInfo& file) {
  return file.path().AsUTF8Unsafe();
}

}

class AgentFileField::DialogRun : public ui::SelectFileDialog::Listener {
 public:
  DialogRun(bc_id field, std::unique_ptr<ui::SelectFileDialog::FileTypeInfo> types)
      : field_(field), types_(std::move(types)) {}
  DialogRun(const DialogRun&) = delete;
  DialogRun& operator=(const DialogRun&) = delete;
  ~DialogRun() override = default;

  bool Create() {
    dialog_ = ui::SelectFileDialog::Create(this, nullptr);
    return !!dialog_;
  }

  void Open(gfx::NativeWindow owner, bool many) {
    scoped_refptr<ui::SelectFileDialog> dialog = dialog_;
    dialog->SelectFile(
        many ? ui::SelectFileDialog::SELECT_OPEN_MULTI_FILE : ui::SelectFileDialog::SELECT_OPEN_FILE,
        std::u16string(), base::FilePath(), types_.get(), types_ ? 1 : 0,
        base::FilePath::StringType(), owner);
  }

  void FieldEnded(gfx::NativeWindow owner) {
    ended_ = true;
    closer_ = platform::EndFileDialog(*dialog_, owner, field_);
    if (!closer_) {
      delete this;
    }
  }

 private:
  void FileSelected(const ui::SelectedFileInfo& file, int index) override {
    Answered({PathOf(file)});
  }
  void MultiFilesSelected(const std::vector<ui::SelectedFileInfo>& files) override {
    std::vector<std::string> paths;
    for (const ui::SelectedFileInfo& file : files) {
      paths.push_back(PathOf(file));
    }
    Answered(std::move(paths));
  }
  void FileSelectionCanceled() override { Answered({}); }

  void Answered(std::vector<std::string> files) {
    if (ended_) {
      closer_.reset();
      LOG(ERROR) << "browser: file field " << field_ << " dialog ended";
    } else {
      auto found = Fields().find(field_);
      if (found != Fields().end() && found->second->run_ == this) {
        found->second->run_ = nullptr;
      }
      base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
          FROM_HERE, base::BindOnce(&AgentFileField::Picked, field_, std::move(files)));
    }
    base::SingleThreadTaskRunner::GetCurrentDefault()->DeleteSoon(FROM_HERE, this);
  }

  const bc_id field_;
  const std::unique_ptr<ui::SelectFileDialog::FileTypeInfo> types_;
  scoped_refptr<ui::SelectFileDialog> dialog_;
  bool ended_ = false;
  std::unique_ptr<platform::FileDialogCloser> closer_;
};

AgentFileField::AgentFileField(bc_id tab,
                               std::string agent,
                               int64_t element,
                               content::WeakDocumentPtr document,
                               FileFieldPlace place,
                               bool many,
                               std::vector<std::string> accepts)
    : tab_(tab),
      agent_(std::move(agent)),
      element_(element),
      document_(std::move(document)),
      place_(std::move(place)),
      many_(many),
      accepts_(std::move(accepts)) {}

AgentFileField::~AgentFileField() {
  if (run_) {
    DialogRun* run = run_;
    run_ = nullptr;
    Window* owner = Window::FromId(window_);
    views::Widget* widget = owner ? owner->widget() : nullptr;
    run->FieldEnded(widget ? widget->GetNativeWindow() : gfx::NativeWindow());
  }
}

bc_id AgentFileField::Shown(bc_id tab,
                            int64_t element,
                            content::RenderFrameHost& frame,
                            FileFieldPlace place,
                            bool many,
                            std::vector<std::string> accepts) {
  const Space::Agent* agent = AgentOf(tab);
  if (!agent) {
    return 0;
  }
  TabEnded(tab);
  const bc_id id = g_next_field++;
  Fields()[id] = base::WrapUnique(new AgentFileField(tab, agent->id, element,
                                                     frame.GetWeakDocumentPtr(), std::move(place),
                                                     many, std::move(accepts)));
  LOG(ERROR) << "browser: file field " << id << " shown in " << tab;
  return id;
}

bool AgentFileField::Choose(bc_id id, bc_id window) {
  auto found = Fields().find(id);
  Window* owner = Window::FromId(window);
  views::Widget* widget = owner ? owner->widget() : nullptr;
  if (found == Fields().end() || found->second->asked_ || !widget) {
    return false;
  }
  AgentFileField& field = *found->second;
  if (!field.document_.AsRenderFrameHostIfValid() || !IsAgents(field.tab_, field.agent_) ||
      IsHeld(field.tab_)) {
    field.asked_ = true;
    LOG(ERROR) << "browser: file field " << id << " left before the dialog";
    End(id, BC_FILE_FIELD_LEFT, 0);
    return true;
  }
  auto run = std::make_unique<DialogRun>(id, TypesOf(field.accepts_));
  if (!run->Create()) {
    LOG(ERROR) << "browser: file field " << id << " has no dialog";
    return false;
  }
  field.asked_ = true;
  field.window_ = window;
  field.run_ = run.release();
  LOG(ERROR) << "browser: file field " << id << " dialog over window " << window;
  field.run_->Open(widget->GetNativeWindow(), field.many_);
  return true;
}

bool AgentFileField::Put(bc_id id, std::vector<std::string> files) {
  auto found = Fields().find(id);
  if (found == Fields().end() || found->second->asked_) {
    return false;
  }
  AgentFileField& field = *found->second;
  content::RenderFrameHost* frame = field.document_.AsRenderFrameHostIfValid();
  FileFieldPutNow now;
  now.same_document =
      frame && frame->GetDevToolsFrameToken().ToString() == field.place_.frame;
  now.origin = frame ? frame->GetLastCommittedOrigin().Serialize() : std::string();
  now.agents = IsAgents(field.tab_, field.agent_);
  now.held = IsHeld(field.tab_);
  now.many = field.many_;
  if (!MayPutFiles(field.place_, now, files.size())) {
    LOG(ERROR) << "browser: file field " << id << " put refused";
    return false;
  }
  field.asked_ = true;
  LOG(ERROR) << "browser: file field " << id << " put " << files.size();
  std::vector<std::string> checked = files;
  base::ThreadPool::PostTaskAndReplyWithResult(
      FROM_HERE, {base::MayBlock(), base::TaskPriority::USER_BLOCKING},
      base::BindOnce(&AnyFolder, std::move(checked)),
      base::BindOnce(&AgentFileField::Checked, id, std::move(files)));
  return true;
}

void AgentFileField::Drop(bc_id id) {
  End(id, BC_FILE_FIELD_CLOSED, 0);
}

void AgentFileField::TabEnded(bc_id tab) {
  std::vector<bc_id> ended;
  for (const auto& [id, field] : Fields()) {
    if (field->tab_ == tab) {
      ended.push_back(id);
    }
  }
  for (bc_id id : ended) {
    End(id, BC_FILE_FIELD_CLOSED, 0);
  }
}

bool AgentFileField::PageMayOpen(content::WebContents* contents, int kind) {
  const bc_id tab = contents ? Tab::IdOf(contents) : 0;
  const Space::Agent* agent = tab ? AgentOf(tab) : nullptr;
  if (PageMayOpenFileDialog(agent != nullptr, tab && IsHeld(tab))) {
    return true;
  }
  LOG(ERROR) << "browser: page file dialog " << tab << " kind " << kind
             << " refused: an agent's tab";
  NoteRefused(agent_permission_rule::Kind::kFilePicker, contents);
  return false;
}

void AgentFileField::PageChose(content::WebContents* contents, bool any) {
  const bc_id tab = contents ? Tab::IdOf(contents) : 0;
  if (!TellsHeldFilesChosen(tab && IsHeld(tab), any)) {
    return;
  }
  LOG(ERROR) << "browser: page files chosen in held " << tab;
  base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(
                     [](bc_id tab) {
                       if (Host().held_files_chosen) {
                         Host().held_files_chosen(Host().context, tab);
                       }
                     },
                     tab));
}

void AgentFileField::Picked(bc_id id, std::vector<std::string> files) {
  auto found = Fields().find(id);
  if (found == Fields().end()) {
    return;
  }
  LOG(ERROR) << "browser: file field " << id << " chose " << files.size();
  if (files.empty()) {
    End(id, BC_FILE_FIELD_NONE, 0);
    return;
  }
  std::vector<std::string> checked = files;
  base::ThreadPool::PostTaskAndReplyWithResult(
      FROM_HERE, {base::MayBlock(), base::TaskPriority::USER_BLOCKING},
      base::BindOnce(&AnyFolder, std::move(checked)),
      base::BindOnce(&AgentFileField::Checked, id, std::move(files)));
}

void AgentFileField::Checked(bc_id id, std::vector<std::string> files, bool folder) {
  auto found = Fields().find(id);
  if (found == Fields().end()) {
    return;
  }
  AgentFileField& field = *found->second;
  if (folder) {
    LOG(ERROR) << "browser: file field " << id << " chose a folder";
    End(id, BC_FILE_FIELD_NONE, 0);
    return;
  }
  content::WebContents* contents = Tab::FromId(field.tab_);
  AgentPage* page = contents ? AgentPage::FromWebContents(contents) : nullptr;
  const size_t count = files.size();
  if (!page) {
    End(id, BC_FILE_FIELD_LEFT, 0);
    return;
  }
  page->Fill(field.element_, std::move(files), base::BindOnce(&AgentFileField::Lands, id, count),
             base::BindOnce(
                 [](bc_id id, int count, bool put) {
                   LOG(ERROR) << "browser: file field " << id << (put ? " filled" : " left");
                   End(id, put ? BC_FILE_FIELD_PUT : BC_FILE_FIELD_LEFT, put ? count : 0);
                 },
                 id, static_cast<int>(count)));
}

bool AgentFileField::Lands(bc_id id, size_t count, const FileFieldNow& read) {
  auto found = Fields().find(id);
  if (found == Fields().end()) {
    return false;
  }
  const AgentFileField& field = *found->second;
  FileFieldNow now = read;
  content::RenderFrameHost* frame = field.document_.AsRenderFrameHostIfValid();
  now.same_document =
      frame && frame->GetDevToolsFrameToken().ToString() == field.place_.frame;
  now.agents = IsAgents(field.tab_, field.agent_);
  now.held = IsHeld(field.tab_);
  return FilesLand(field.place_, now, count);
}

void AgentFileField::End(bc_id id, int result, int count) {
  auto found = Fields().find(id);
  if (found == Fields().end()) {
    return;
  }
  const bool asked = found->second->asked_;
  Fields().erase(found);
  if (!asked) {
    return;
  }
  base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(
                     [](bc_id id, int result, int count) {
                       if (Host().file_field_done) {
                         Host().file_field_done(Host().context, id, result, count);
                       }
                     },
                     id, result, count));
}

}
