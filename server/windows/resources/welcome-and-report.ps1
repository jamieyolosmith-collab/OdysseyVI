# OdysseyVI server script (1.1.3B61): a welcome for each player who joins, and two chat commands:
#   /online           who's on the server
#   /report <text>    tells the admins (an alert in OdzAdmin and in the server's window)
# Started by the server with it. To turn it off, put _ at the front of its name (_welcome-and-report.ps1).
# How scripts work, and every event and command: README.txt in this folder.

try {
    [Console]::InputEncoding = New-Object System.Text.UTF8Encoding $false
    [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
} catch {}

# A command to the server: one line of JSON.
function Send($what) {
    [Console]::Out.WriteLine(($what | ConvertTo-Json -Compress))
    [Console]::Out.Flush()
}

Send @{ 'do' = 'command'; name = 'online' }
Send @{ 'do' = 'command'; name = 'report' }
$asking = @()

# Each event from the server: one line of JSON (none left: the server stopped, so this does too).
while ($null -ne ($line = [Console]::In.ReadLine())) {
    try { $e = $line | ConvertFrom-Json } catch { continue }
    if ($e.event -eq 'join') {
        Send @{ 'do' = 'tell'; id = $e.id; text = "Welcome, $($e.name)! /online shows who's on; /report tells the admins something" }
    }
    elseif ($e.event -eq 'command' -and $e.command -eq 'online') {
        $asking += $e.id
        Send @{ 'do' = 'players' }
    }
    elseif ($e.event -eq 'command' -and $e.command -eq 'report') {
        if ("$($e.args)".Trim()) {
            Send @{ 'do' = 'alert'; text = "Report from $($e.name): $($e.args)" }
            Send @{ 'do' = 'tell'; id = $e.id; text = 'Thanks: the admins have been told' }
        } else {
            Send @{ 'do' = 'tell'; id = $e.id; text = 'Write what to report: /report what happened' }
        }
    }
    elseif ($e.event -eq 'players') {
        $all = @($e.players)
        $names = ($all | ForEach-Object { $_.name }) -join ', '
        foreach ($id in $asking) {
            Send @{ 'do' = 'tell'; id = $id; text = "Online ($($all.Count)): $names" }
        }
        $asking = @()
    }
}
