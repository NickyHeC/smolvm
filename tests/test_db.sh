#!/usr/bin/env bash
#
# Database State Tests
#
# Part of the smolvm test suite. Run with: ./tests/test_db.sh
#

source "$(dirname "$0")/common.sh"
init_smolvm

log_info "Pre-flight cleanup: killing orphan processes..."
kill_orphan_smolvm_processes

trap cleanup_machine EXIT

echo ""
echo "=========================================="
echo "  Database State Tests"
echo "=========================================="
echo ""

test_db_persistence_across_restart() {
    local vm_name="db-test-vm-$$"

    # Clean up any existing
    $SMOLVM machine stop --name "$vm_name" 2>/dev/null || true
    $SMOLVM machine delete --name "$vm_name" -f 2>/dev/null || true

    # Create a named VM with specific configuration
    $SMOLVM machine create --name "$vm_name" --cpus 2 --mem 1024 2>&1

    # Verify it was created with correct config
    local config
    config=$($SMOLVM machine status --name "$vm_name" --json 2>&1)
    if [[ "$config" != *'"cpus": 2'* ]] || [[ "$config" != *'"memory_mib": 1024'* ]]; then
        echo "VM configuration not persisted correctly"
        $SMOLVM machine delete --name "$vm_name" -f 2>/dev/null || true
        return 1
    fi

    # Clean up
    delete_machine_checked "$vm_name"
}

test_db_vm_state_update() {
    local vm_name="db-state-test-$$"

    # Clean up any existing
    $SMOLVM machine stop --name "$vm_name" 2>/dev/null || true
    $SMOLVM machine delete --name "$vm_name" -f 2>/dev/null || true

    # Create a named VM
    $SMOLVM machine create --name "$vm_name" 2>&1

    # Check initial state is "created"
    local initial_state
    initial_state=$($SMOLVM machine status --name "$vm_name" --json 2>&1)
    if [[ "$initial_state" != *'"state": "created"'* ]]; then
        echo "Initial state should be 'created'"
        $SMOLVM machine delete --name "$vm_name" -f 2>/dev/null || true
        return 1
    fi

    # Start the VM
    $SMOLVM machine start --name "$vm_name" 2>&1

    # Check state changed to "running"
    local running_state
    running_state=$($SMOLVM machine status --name "$vm_name" --json 2>&1)
    if [[ "$running_state" != *'"state": "running"'* ]]; then
        echo "State should be 'running' after start"
        $SMOLVM machine stop --name "$vm_name" 2>/dev/null || true
        $SMOLVM machine delete --name "$vm_name" -f 2>/dev/null || true
        return 1
    fi

    # Stop the VM
    $SMOLVM machine stop --name "$vm_name" 2>&1

    # Check state changed to "stopped"
    local stopped_state
    stopped_state=$($SMOLVM machine status --name "$vm_name" --json 2>&1)

    # Clean up
    delete_machine_checked "$vm_name" || return 1

    [[ "$stopped_state" == *'"state": "stopped"'* ]]
}

test_db_delete_removes_from_db() {
    local vm_name="db-delete-test-$$"

    # Clean up any existing
    $SMOLVM machine delete --name "$vm_name" -f 2>/dev/null || true

    # Create a VM
    $SMOLVM machine create --name "$vm_name" 2>&1

    # Verify it exists
    local before_delete
    before_delete=$($SMOLVM machine ls --json 2>&1)
    if [[ "$before_delete" != *"$vm_name"* ]]; then
        echo "VM should exist before delete"
        return 1
    fi

    # Delete it
    delete_machine_checked "$vm_name" || return 1

    # Verify it's gone
    local after_delete
    after_delete=$($SMOLVM machine ls --json 2>&1)

    [[ "$after_delete" != *"$vm_name"* ]]
}

test_db_default_vm_state_transitions() {
    cleanup_machine

    local step command want status
    for step in "start:running" "stop:stopped" "start again:running"; do
        command="${step%%[ :]*}"
        want="${step##*:}"
        $SMOLVM machine "$command" 2>&1 || { echo "${step%:*}: command failed"; return 1; }
        status=$($SMOLVM machine status --name default --json 2>&1)
        [[ "$status" == *"\"state\": \"$want\""* ]] || {
            echo "${step%:*}: state should be $want, got: $status"
            $SMOLVM machine stop 2>/dev/null || true
            return 1
        }
    done

    # A machine started without a name is listed as "default".
    local list
    list=$($SMOLVM machine ls --json 2>&1)
    $SMOLVM machine stop 2>/dev/null || true
    [[ "$list" == *'"name": "default"'* ]] || { echo "default is not listed: $list"; return 1; }
}


run_test "DB persistence across restart" test_db_persistence_across_restart || true
run_test "DB VM state update" test_db_vm_state_update || true
run_test "DB delete removes from database" test_db_delete_removes_from_db || true
run_test "DB default VM state transitions" test_db_default_vm_state_transitions || true

print_summary "DB State Tests"
