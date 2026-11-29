# kotlinx.serialization: R8 must keep the generated serializers reachable by reflection-free lookup
# (Companion.serializer()) for every @Serializable class in the app and the JSON format itself.
-keepattributes *Annotation*, InnerClasses
-dontnote kotlinx.serialization.**

-keepclassmembers class kotlinx.serialization.json.** {
    *** Companion;
}
-keepclasseswithmembers class kotlinx.serialization.json.** {
    kotlinx.serialization.KSerializer serializer(...);
}

-keep,includedescriptorclasses class space.nazarii.kazanok.**$$serializer { *; }
-keepclassmembers class space.nazarii.kazanok.** {
    *** Companion;
}
-keepclasseswithmembers class space.nazarii.kazanok.** {
    kotlinx.serialization.KSerializer serializer(...);
}
