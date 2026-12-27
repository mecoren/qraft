package cn.wait.qraft.mobile

import android.content.Context

object AndroidRuntime {
    lateinit var appContext: Context
        private set

    private var pdfBoxReady = false

    fun init(context: Context) {
        appContext = context.applicationContext
    }

    /** PDFBox 资源在首次使用 PDF 能力时再初始化，避免冷启动主线程扫描 assets。 */
    fun preparePdf() {
        if (pdfBoxReady) return
        synchronized(this) {
            if (pdfBoxReady) return
            if (::appContext.isInitialized) {
                com.tom_roush.pdfbox.android.PDFBoxResourceLoader.init(appContext)
                pdfBoxReady = true
            }
        }
    }
}
