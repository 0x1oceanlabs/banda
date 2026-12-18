# What R8 must leave alone in an app that uses this module.
#
# JNA finds its counterparts in `libjnidispatch.so` by name from native
# code, and reads the fields of every Structure and the method of every
# Callback by reflection. Its AAR ships no rules of its own.
-keep class com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.** { public *; }
-dontwarn java.awt.**

# UniFFI's bindings: `Native.register` binds each `external fun` to the
# symbol of the same name in libbanda_link_ffi.so, and the structures'
# fields are read in the order `@Structure.FieldOrder` names.
-keep class so.banda.link.uniffi.** { *; }

# The one plain JNI call: the library looks its class and method up by name.
-keep class so.banda.link.AndroidContext { *; }
