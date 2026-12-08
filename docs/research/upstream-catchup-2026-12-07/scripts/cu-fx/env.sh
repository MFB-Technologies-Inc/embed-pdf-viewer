# CU-FX (2026-12-07, fix wave 2). usage: source env.sh   in the arm64 container.
# The CU-C7 environment (../cu-c7/env-c7.sh) on /workspaces/wt/CU-C7, which this job switched to
# the branch research/catchup-2026-12-07-fx, with the logs in /workspaces/logs/CU-FX.
source /workspaces/wt/CU-C7/docs/research/upstream-catchup-2026-12-07/scripts/cu-c7/env-c7.sh /workspaces/wt/CU-C7
export L=/workspaces/logs/CU-FX
mkdir -p "$L"
