package android.view

open class View { var contentDescription: CharSequence? = null }
open class ViewGroup : View() { val childCount = 0; fun getChildAt(i: Int): View = View() }
