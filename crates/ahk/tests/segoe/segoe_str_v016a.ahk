SegoeStr(MarkupStr)                               ;  v0.16a by SKAN for WiseGui.ah2 on D89A/D89P @ autohotkey.com/r?p=610195
{
    Local  C, S, D, F, N, O := "", L := StrLen(MarkupStr)

                    OrdAdd(M) =>  M =   1  ?  ( C := 0x1D62F,   S := 0x1D629,   D := 0x1D7C6 )  ;  Monospace
                               :  M =   2  ?  ( C := 0x1D55F,   S := 0x1D559,   D := 0x1D7B2 )  ;  Sans-Serif
                               :  M =   3  ?  ( C := 0x1D593,   S := 0x1D58D,   D := 0x1D7BC )  ;  Sans-Serif Bold
                               :  M =   4  ?  ( C := 0x1D3BF,   S := 0x1D3B9,   D := 0x1D79E )  ;  Bold
                               :  M =   5  ?  ( C := 0x1D3F3,   S := 0,         D := 0       )  ;  Italic
                               :  M =   6  ?  ( C := 0x1D427,   S := 0x1D421,   D := 0       )  ;  Bold Italic
                               :  M =   7  ?  ( C := 0x1D48F,   S := 0x1D489,   D := 0       )  ;  Bold Script
                               :  M =   8  ?  ( C := 0x1D5C7,   S := 0x1D5C1,   D := 0       )  ;  Sans-Serif Italic
                               :  M =   9  ?  ( C := 0x1D5FB,   S := 0x1D5F5,   D := 0       )  ;  Sans-Serif Bold Italic
                               :  M == "a" ?  ( C := 0x1F0EF,   S := 0,         D := 0       )  ;  Squared Latin
                               :  M == "A" ?  ( C := 0x1F12F,   S := 0,         D := 0       )  ;  Negative Squared Latin
                               :  M == "B" ?  ( C := 0x1F0CF,   S := 0x0243B,   D := 0       )  ;  Parenthesized Latin
                               :  M == "c" ?  ( C := 0x02475,   S := 0x0246F,   D := 0       )  ;  Circled Latin
                               :  M == "C" ?  ( C := 0x1F10F,   S := 0,         D := 0       )  ;  Negative Circled Latin
                               :  M == "D" ?  ( C := 0,         S := 0x1D4F1,   D := 0x1D7A8 )  ;  Double-Struck
                               :  M == "E" ?  ( C := 0x1F5C0,   S := 0x1F5BA,   D := 0       )  ;  Emoticons
                               :  M == "F" ?  ( C := 0x1F1A5,   S := 0,         D := 0       )  ;  Regional Indicator Symbol
                               :  M =  "_" ?  ( C := 0,         S := 0,         D := 0x02050 )  ;  Subscript
                                           :  ( C := 0,         S := 0,         D := 0       )

    Loop Parse SubStr(MarkupStr, 1, L - 1), SubStr(MarkupStr, L)
    {
         If ( (F := StrSplit(A_LoopField, ":",,2)).Length < 2 Or F[1] = 0 )
               O .= F.Length < 2 ? A_LoopField : F[2]

         Else  If ( F[1] == "U" )
                    O .= Chr(F[2])

         Else  Loop Parse, F[2]
               {
                    OrdAdd(F[1])
                  , N := Ord(A_LoopField)
                  , N += ( N > 64 and N < 91  ? C  ;  Caps   =  ABCDEFGHIJKLMNOPQRSTUVWXYZ
                         : N > 96 and N < 123 ? S  ;  Small  =  abcdefghijklmnopqrstuvwxyz
                         : N > 47 and N < 58  ? D  ;  Digits =  0123456789
                         : 0 )
                  , O .= Chr(N)
               }
    }

    Return O
}

;*ScriptEnd*SegoeStr.ah2

#Requires AutoHotkey v2.0
#SingleInstance

MyGui := Gui(, SegoeStr("6:SegoeStr() demo\"))
MyGui.SetFont("s16", "Segoe UI Symbol")
MyGui.AddText(, SegoeStr( "Segoe UI Symbol`n"
                          "0) \0:Normal`n"
                          "1) \1:AZaz09\ (Monospace)`n"
                          "2) \2:AZaz09\ (Sans-Serif)`n"
                          "3) \3:AZaz09\ (Sans-Serif Bold)`n"
                          "4) \4:AZaz09\ (Bold)`n"
                          "5) \5:AZ\ (Italic)`n"
                          "6) \6:AZaz\ (Bold Italic)`n"
                          "7) \7:AZaz\ (Bold Script)`n"
                          "8) \8:AZaz\ (Sans-Serif Italic)`n"
                          "9) \9:AZaz\ (Sans-Serif Bold Italic)`n"
                          "a) \a:AZ\ (Squared Latin)`n"
                          "A) \A:AZ\ (Negative Squared Latin)`n"
                          "B) \B:AZaz\ (Parenthesized Latin)`n"
                          "c) \c:AZ\ (Circled Latin)`n"
                          "C) \C:AZ\ (Negative Circled Latin)`n"
                          "D) \D:az09\ (Double-Struck)`n"
                          "E) \E:AZaz\ (AZaz Emoticons)`n"
                          "F) \F:AZ\ (Regional Indicator Symbol)`n"
                          "_) \_:09\ (Subscript)`n\"
                        ) )

MyGui.Show("AutoSize")
