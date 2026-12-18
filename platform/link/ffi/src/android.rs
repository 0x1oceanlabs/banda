//! Android alone. iroh there reads the system's DNS servers and its
//! network interfaces through JNI, which take the JavaVM and a Context
//! from `ndk-context`; with none set, the first dial ends the process.
//! UniFFI's bindings call through JNA and hand over neither, so this one
//! function is plain JNI: `so.banda.link.AndroidContext.install(context)`,
//! called by the frame's module before `link_start`.

use jni::JNIEnv;
use jni::objects::{JClass, JObject};
use std::sync::Once;

static INSTALLED: Once = Once::new();

#[unsafe(no_mangle)]
pub extern "system" fn Java_so_banda_link_AndroidContext_install<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    context: JObject<'local>,
) {
    // Once a process: `ndk-context` refuses a second, and a reload of
    // the JavaScript makes the module again under the loaded library.
    INSTALLED.call_once(|| {
        let (Ok(vm), Ok(context)) = (env.get_java_vm(), env.new_global_ref(context)) else {
            return;
        };
        let pointer = context.as_obj().as_raw();
        // Both must stay valid until the process ends: the reference
        // is never freed.
        std::mem::forget(context);
        unsafe {
            ndk_context::initialize_android_context(
                vm.get_java_vm_pointer().cast(),
                pointer.cast(),
            );
        }
    });
}
