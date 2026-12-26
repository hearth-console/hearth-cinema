#include "hearth-kit-ui/transfers_android.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QJniObject>

namespace hearth::kit {

void keepTransferring(bool allowsMetered) {
  QNativeInterface::QAndroidApplication::runOnAndroidMainThread([allowsMetered] {
    QJniObject::callStaticMethod<void>(
        "io/github/hearth_console/kit/Transfers", "keep",
        "(Landroid/app/Activity;Z)V",
        QNativeInterface::QAndroidApplication::context().object(),
        static_cast<jboolean>(allowsMetered));
  });
}

} // namespace hearth::kit
