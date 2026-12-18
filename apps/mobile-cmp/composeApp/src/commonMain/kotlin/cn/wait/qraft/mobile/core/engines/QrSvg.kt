package cn.wait.qraft.mobile.core.engines

/** 已编码二维码矩阵到矢量 SVG 的纯函数渲染器；不引入任何平台或 UI 依赖。 */
object QrSvg {
    fun render(matrix: Array<BooleanArray>, margin: Int = 4, moduleSize: Int = 8): String {
        require(matrix.isNotEmpty() && matrix[0].isNotEmpty()) { "二维码矩阵不能为空" }
        val rows = matrix.size
        val columns = matrix[0].size
        require(matrix.all { it.size == columns }) { "二维码矩阵行宽不一致" }
        require(margin >= 0 && moduleSize > 0) { "二维码边距与模块尺寸非法" }

        val fullColumns = columns + margin * 2
        val fullRows = rows + margin * 2
        val width = fullColumns * moduleSize
        val height = fullRows * moduleSize
        val path = StringBuilder()
        for (y in 0 until rows) {
            for (x in 0 until columns) {
                if (!matrix[y][x]) continue
                val left = (x + margin) * moduleSize
                val top = (y + margin) * moduleSize
                path.append('M').append(left).append(' ').append(top)
                    .append('h').append(moduleSize)
                    .append('v').append(moduleSize)
                    .append('h').append(-moduleSize).append('z')
            }
        }
        return buildString {
            append("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n")
            append("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"$width\" height=\"$height\" ")
            append("viewBox=\"0 0 $width $height\" shape-rendering=\"crispEdges\">\n")
            append("<rect width=\"100%\" height=\"100%\" fill=\"#FFFFFF\"/>\n")
            append("<path d=\"").append(path).append("\" fill=\"#000000\"/>\n")
            append("</svg>\n")
        }
    }
}
