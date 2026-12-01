$env:JAVA_HOME = "D:\Projects\AndroidTools\jdk"
$env:ANDROID_HOME = "D:\Projects\AndroidTools\sdk"
$env:ANDROID_SDK_ROOT = $env:ANDROID_HOME
$env:GRADLE_USER_HOME = "D:\Projects\AndroidTools\gradle-home"
$env:ANDROID_AVD_HOME = "D:\Projects\AndroidTools\avd"
& "D:\Projects\AndroidTools\gradle\bin\gradle.bat" -p $PSScriptRoot --console=plain @args
exit $LASTEXITCODE
