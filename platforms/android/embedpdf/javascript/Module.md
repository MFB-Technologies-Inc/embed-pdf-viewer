# Module embedpdf-javascript

PDF JavaScript for the viewer, run in the platform's JavaScript sandbox from
`androidx.javascriptengine`. Pass a `JavaScriptSandboxEngineFactory` to the actions plugin's
JavaScript config to turn it on. The module is separate so only an app that wants PDF JavaScript
takes the sandbox library. Below API 26 the factory reports JavaScript unavailable and the viewer
runs without it.

See the [Android guides](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/) for installation and examples.
