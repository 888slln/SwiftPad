using System;
using System.Runtime.InteropServices;
using System.Text;
using System.Collections.Generic;
using System.Diagnostics;
using System.Threading;
public class Probe {
 public delegate bool CB(IntPtr h,IntPtr p);
 [DllImport("user32.dll")] static extern bool EnumWindows(CB f,IntPtr p);
 [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h,CB f,IntPtr p);
 [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out int id);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] static extern bool IsWindow(IntPtr h);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,StringBuilder b,int n);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h,int m,IntPtr w,IntPtr l);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern bool PostMessage(IntPtr h,int m,IntPtr w,IntPtr l);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h,int m,IntPtr w,string s); public static bool SetWindowText(IntPtr h,string s){return SendMessage(h,12,IntPtr.Zero,s)!=IntPtr.Zero;}
 [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,[Out]int[] r);
 // Left, top, right and bottom on the screen.
 public static int[] Box(IntPtr h){var r=new int[4];GetWindowRect(h,r);return r;}
 public static long S(IntPtr h,int m,int a=0,int b=0){return SendMessage(h,m,(IntPtr)a,(IntPtr)b).ToInt64();}
 public static string Class(IntPtr h){var b=new StringBuilder(128);GetClassName(h,b,128);return b.ToString();}
 public static IntPtr Window(int pid){IntPtr found=IntPtr.Zero;EnumWindows((h,p)=>{int id;GetWindowThreadProcessId(h,out id);if(id==pid&&IsWindowVisible(h)&&(Class(h)=="SwiftPadWindow"||Class(h)=="Notepad++"||Class(h)=="Notepad")){found=h;return false;}return true;},IntPtr.Zero);return found;}
 // Wait for a program's window, so slow or busy computers don't fail a test.
 public static IntPtr Opened(int pid){var w=Stopwatch.StartNew();bool late=false;while(w.ElapsedMilliseconds<20000){IntPtr h=Window(pid);if(h!=IntPtr.Zero){if(late)Thread.Sleep(400);Settle(h);return h;}late=true;Thread.Sleep(20);}throw new Exception("The window did not open");}
 // Wait until the program has done everything it was asked, up to 10 seconds. A number that only
 // matters for printing goes last in its queue, and then none of its threads may have work left.
 static int mark;
 public static void Settle(IntPtr h){
  int id;if(GetWindowThreadProcessId(h,out id)==0)return;
  var w=Stopwatch.StartNew();
  foreach(var e in Children(h,"Scintilla")){
   int n=++mark%9+1;PostMessage(e,2146,(IntPtr)n,IntPtr.Zero);
   while(S(e,2147)!=n&&IsWindow(e)&&w.ElapsedMilliseconds<10000)Thread.Sleep(5);
   break;
  }
  while(w.ElapsedMilliseconds<10000){
   bool busy=false;
   try{using(var p=Process.GetProcessById(id))foreach(ProcessThread t in p.Threads)busy|=t.ThreadState!=System.Diagnostics.ThreadState.Wait&&t.ThreadState!=System.Diagnostics.ThreadState.Terminated;}
   catch(ArgumentException){return;}catch(InvalidOperationException){return;}
   if(!busy)return;
   Thread.Sleep(5);
  }
 }
 public static IntPtr[] Children(IntPtr h,string name){var l=new List<IntPtr>();EnumChildWindows(h,(c,p)=>{if(IsWindowVisible(c)&&(name==""||Class(c)==name))l.Add(c);return true;},IntPtr.Zero);return l.ToArray();}
 public static double[] Run(string exe,string args,long bytes,int files){
 bool swift=exe.EndsWith("SwiftPad.exe"),classic=exe.EndsWith("classic-notepad.exe");var sw=Stopwatch.StartNew();
 using(var p=Process.Start(new ProcessStartInfo(exe,args){UseShellExecute=false})){
 double visible=-1;
 try{while(sw.ElapsedMilliseconds<120000&&!p.HasExited){
 IntPtr h=Window(p.Id);
 if(h!=IntPtr.Zero){
 if(visible<0)visible=sw.Elapsed.TotalMilliseconds;
 foreach(var e in Children(h,classic?"Edit":"Scintilla")){
 if(classic){if(S(e,14)!=bytes)continue;}else if(S(e,2006)!=bytes||S(e,2140)!=(bytes==1048576?1:0))continue;
 if(files>0){bool loaded=false;foreach(var c in Children(h,swift?"ListBox":"SysTreeView32"))if(S(c,swift?395:4357)>=files+1)loaded=true;if(!loaded)continue;}
 S(h,0);var ready=sw.Elapsed.TotalMilliseconds;
 Thread.Sleep(120);p.Refresh();
 var result=new double[]{visible,ready,p.WorkingSet64/1048576.0,p.PrivateMemorySize64/1048576.0};
 PostMessage(h,16,IntPtr.Zero,IntPtr.Zero);if(!p.WaitForExit(files==100000?5000:60000)) {
 // Very large folders only: end a program that has closed its window but is still shutting down.
 if(files!=100000 || Window(p.Id)!=IntPtr.Zero)throw new Exception("Did not close");
 p.Kill();p.WaitForExit();
 }return result;
 }}
 Thread.Sleep(1);
 }throw new Exception("No matching window or contents for "+exe+" "+args);}
 finally{if(!p.HasExited)p.Kill();}
 }}
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr h,int m,IntPtr n,StringBuilder s);
 public static string Text(IntPtr h){var b=new StringBuilder(1000);SendMessage(h,13,(IntPtr)1000,b);return b.ToString();}
 // A window of this program that isn't the main one, such as a message, a menu or the find popup.
 public static IntPtr Popup(int pid,string name){IntPtr found=IntPtr.Zero;EnumWindows((h,p)=>{int id;GetWindowThreadProcessId(h,out id);if(id==pid&&IsWindowVisible(h)&&Class(h)==name){found=h;return false;}return true;},IntPtr.Zero);return found;}
 [DllImport("kernel32.dll")] static extern int GetCurrentThreadId();
 [DllImport("user32.dll")] static extern bool AttachThreadInput(int a,int b,bool on);
 [DllImport("user32.dll")] static extern bool SetKeyboardState(byte[] k);
 [DllImport("user32.dll")] static extern IntPtr SetFocus(IntPtr h);
 // Press a key with "c" for Ctrl, "s" for Shift and "a" for Alt. This shares the key state with the
 // window instead of sending real keystrokes, which would go to whatever is in front.
 public static void Press(IntPtr h,int key,string with=""){
  int id,t=(int)GetWindowThreadProcessId(h,out id),me=GetCurrentThreadId();AttachThreadInput(me,t,true);
  try{SetFocus(h);var k=new byte[256];
   if(with.Contains("c"))k[17]=k[162]=128;if(with.Contains("s"))k[16]=k[160]=128;if(with.Contains("a"))k[18]=k[164]=128;
   SetKeyboardState(k);PostMessage(h,with.Contains("a")?260:256,(IntPtr)key,(IntPtr)1);Thread.Sleep(220);SetKeyboardState(new byte[256]);
  }finally{AttachThreadInput(me,t,false);}
 }
}
