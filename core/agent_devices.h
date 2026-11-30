#ifndef BROWSER_CORE_AGENT_DEVICES_H_
#define BROWSER_CORE_AGENT_DEVICES_H_

#include <memory>

#include "content/public/browser/bluetooth_delegate.h"
#include "content/public/browser/hid_delegate.h"
#include "content/public/browser/serial_delegate.h"
#include "content/public/browser/usb_delegate.h"

namespace browser_core {

std::unique_ptr<content::UsbDelegate> MakeUsbDelegate();
std::unique_ptr<content::HidDelegate> MakeHidDelegate();
std::unique_ptr<content::SerialDelegate> MakeSerialDelegate();
std::unique_ptr<content::BluetoothDelegate> MakeBluetoothDelegate();

}

#endif
