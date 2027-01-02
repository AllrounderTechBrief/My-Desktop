# Security: what runs by itself and what you do

## By itself
- **Every day** GitHub checks the parts inside the apps against two public lists: known holes (OSV) and holes that attackers already use (CISA KEV). It keeps one GitHub issue up to date. If a part is on the attackers' list, the run turns red and GitHub emails you.
- **In the app:** Settings → Help & About → Report a security problem opens an email to Support@thestreamic.in.

It cannot know about a hole in our own code that nobody has reported, and it cannot send the EU report. The EU site has no automatic entry.

## Do once (10 minutes)
1. Make an EU Login at https://ecas.ec.europa.eu and turn on two-step sign-in.
2. Open https://portal.cra-srp.enisa.europa.eu → Assigned Representative → choose the Irish team (CSIRT-IE, part of the NCSC) → type: Prerak Mehta, trading as The Streamic.
3. Save this page where you can find it.

## When a red email or a security report arrives
1. Tell Claude: **security alert**. Claude checks if the hole can be reached in the app, and makes the fix.
2. If attackers really use a hole in our app, or a serious incident hit its security, report on the EU site:
   - **within 24 hours:** early warning
   - **within 72 hours:** what it is, how bad, what users should do
   - **within 14 days after the fix is out:** final report (one month for an incident)
3. Upload the fixed version to the Store and tell users if they must act.
A hole that is only known, and not used against anyone, needs an update but no report.

## Text for the early warning
> Manufacturer: Prerak Mehta, trading as The Streamic, Dublin, Ireland. Support@thestreamic.in
> Product: [name and version], Windows app, distributed in the EU through [Microsoft Store / website].
> We became aware on [date, time] of [an actively exploited vulnerability / a severe incident]: [CVE number or one sentence].
> Source: [who told us]. Suspected unlawful or malicious: [yes / no / not known]. Member States affected: [all where the Store offers it / not known].
> Measures so far: [fix in progress / version withdrawn / users told]. The next report follows within 72 hours.
