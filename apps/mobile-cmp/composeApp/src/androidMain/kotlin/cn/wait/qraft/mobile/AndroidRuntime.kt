package cn.wait.qraft.mobile

import android.content.Context

object AndroidRuntime {
    lateinit var appContext: Context
        private set

    fun init(context: Context) {
        appContext = context.applicationContext
        com.tom_roush.pdfbox.android.PDFBoxResourceLoader.init(appContext)
    }
}
