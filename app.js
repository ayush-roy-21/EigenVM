import init, { run_bytecode, get_preset_contracts } from './pkg/evm_wasm.js';

let presets = [];
let currentExecutionResult = null;
let currentStepIndex = -1;
let isPlaying = false;
let playInterval = null;

async function bootstrap() {
    const statusBadge = document.getElementById('engine-status');
    try {
        await init();
        statusBadge.classList.remove('loading');
        statusBadge.innerHTML = '<span class="dot"></span> WASM Engine Ready';
        
        // Load presets
        presets = get_preset_contracts();
        populatePresetsDropdown();
        
        // Set default preset
        if (presets.length > 0) {
            selectPreset(0);
        }

        setupEventListeners();
        executeCurrentBytecode();
    } catch (err) {
        console.error('Failed to initialize WASM engine:', err);
        statusBadge.classList.remove('loading');
        statusBadge.style.color = 'var(--accent-rose)';
        statusBadge.style.borderColor = 'rgba(244, 63, 94, 0.4)';
        statusBadge.innerHTML = '<span class="dot" style="background:var(--accent-rose)"></span> WASM Init Error';
    }
}

function populatePresetsDropdown() {
    const dropdown = document.getElementById('preset-select');
    dropdown.innerHTML = '<option value="-1">-- Select a Curated Preset --</option>';
    presets.forEach((preset, idx) => {
        const opt = document.createElement('option');
        opt.value = idx;
        opt.textContent = preset.name;
        dropdown.appendChild(opt);
    });
}

function selectPreset(index) {
    if (index < 0 || index >= presets.length) return;
    const p = presets[index];
    document.getElementById('bytecode-input').value = p.bytecode;
    document.getElementById('gas-input').value = p.default_gas;
    document.getElementById('preset-desc').textContent = p.description;
    document.getElementById('preset-select').value = index;
    updateByteCount();
}

function updateByteCount() {
    const raw = document.getElementById('bytecode-input').value.trim().replace(/0x|0X|\s+/g, '');
    const bytes = Math.floor(raw.length / 2);
    document.getElementById('byte-counter').textContent = `${bytes} bytes (${raw.length} hex chars)`;
}

function setupEventListeners() {
    document.getElementById('preset-select').addEventListener('change', (e) => {
        const val = parseInt(e.target.value, 10);
        if (val >= 0) {
            selectPreset(val);
            executeCurrentBytecode();
        }
    });

    document.getElementById('bytecode-input').addEventListener('input', () => {
        document.getElementById('preset-select').value = -1;
        document.getElementById('preset-desc').textContent = 'Custom user-entered EVM bytecode.';
        updateByteCount();
    });

    document.getElementById('gas-input').addEventListener('input', () => {
        // validate positive number
    });

    document.querySelectorAll('.quick-gas-buttons .btn-pill').forEach(btn => {
        btn.addEventListener('click', () => {
            document.getElementById('gas-input').value = btn.dataset.gas;
            executeCurrentBytecode();
        });
    });

    document.getElementById('btn-execute').addEventListener('click', () => {
        executeCurrentBytecode();
    });

    // Debugger Stepper Buttons
    document.getElementById('btn-reset').addEventListener('click', () => jumpToStep(-1));
    document.getElementById('btn-prev').addEventListener('click', () => jumpToStep(currentStepIndex - 1));
    document.getElementById('btn-next').addEventListener('click', () => jumpToStep(currentStepIndex + 1));
    document.getElementById('btn-end').addEventListener('click', () => {
        if (currentExecutionResult && currentExecutionResult.trace) {
            jumpToStep(currentExecutionResult.trace.length - 1);
        }
    });
    document.getElementById('btn-play').addEventListener('click', togglePlay);
}

function togglePlay() {
    const playBtn = document.getElementById('btn-play');
    if (isPlaying) {
        clearInterval(playInterval);
        isPlaying = false;
        playBtn.innerHTML = '▶ Auto Step';
    } else {
        if (!currentExecutionResult || !currentExecutionResult.trace.length) return;
        if (currentStepIndex >= currentExecutionResult.trace.length - 1) {
            jumpToStep(-1);
        }
        isPlaying = true;
        playBtn.innerHTML = '⏸ Pause';
        playInterval = setInterval(() => {
            if (currentStepIndex < currentExecutionResult.trace.length - 1) {
                jumpToStep(currentStepIndex + 1);
            } else {
                togglePlay();
            }
        }, 600);
    }
}

function executeCurrentBytecode() {
    if (isPlaying) togglePlay();

    const hexInput = document.getElementById('bytecode-input').value;
    const gasLimitStr = document.getElementById('gas-input').value;
    let gasLimit = 1000000n;
    try {
        gasLimit = BigInt(gasLimitStr || 1000000);
    } catch {
        gasLimit = 1000000n;
    }

    try {
        const result = run_bytecode(hexInput, gasLimit);
        currentExecutionResult = result;
        renderSummary(result, gasLimit);
        renderTraceTable(result.trace);
        renderStorage(result.storage);
        
        // Auto jump to the final step
        if (result.trace && result.trace.length > 0) {
            jumpToStep(result.trace.length - 1);
        } else {
            jumpToStep(-1);
        }
    } catch (err) {
        renderErrorState(err);
    }
}

function renderSummary(result, gasLimit) {
    const statusEl = document.getElementById('summary-status');
    const statusTextEl = document.getElementById('status-text');
    const gasUsedEl = document.getElementById('metric-gas-used');
    const gasRemEl = document.getElementById('metric-gas-rem');
    const memoryEl = document.getElementById('metric-memory');
    const outputEl = document.getElementById('metric-output');
    const gasBarFill = document.getElementById('gas-bar-fill');

    statusEl.className = 'status-badge';
    if (result.success) {
        statusEl.classList.add('status-success');
        statusTextEl.textContent = 'SUCCESS (STOP / RETURN)';
    } else if (result.error) {
        if (result.error.includes('Revert') || (result.output && result.output !== '0x' && !result.success)) {
            statusEl.classList.add('status-revert');
            statusTextEl.textContent = `REVERT: ${result.error}`;
        } else {
            statusEl.classList.add('status-error');
            statusTextEl.textContent = `ERROR: ${result.error}`;
        }
    } else {
        statusEl.classList.add('status-error');
        statusTextEl.textContent = 'HALTED / FAILED';
    }

    gasUsedEl.textContent = result.gas_used.toLocaleString();
    gasRemEl.textContent = result.gas_remaining.toLocaleString();

    const gasLimitNum = Number(gasLimit);
    const pct = gasLimitNum > 0 ? Math.min(100, (Number(result.gas_used) / gasLimitNum) * 100) : 0;
    gasBarFill.style.width = `${pct}%`;

    const finalStep = result.trace && result.trace.length > 0 ? result.trace[result.trace.length - 1] : null;
    const memSize = finalStep ? finalStep.memory_size : 0;
    memoryEl.textContent = `${memSize} bytes (${memSize / 32} words)`;

    outputEl.textContent = result.output && result.output !== '' ? `0x${result.output}` : '(None)';
}

function renderErrorState(err) {
    const statusEl = document.getElementById('summary-status');
    const statusTextEl = document.getElementById('status-text');
    statusEl.className = 'status-badge status-error';
    statusTextEl.textContent = `PARSE / DECODE ERROR: ${err}`;
    
    document.getElementById('trace-table-body').innerHTML = '<tr><td colspan="5" style="text-align:center;color:var(--accent-rose);padding:2rem;">Failed to parse or execute bytecode. Check hex format.</td></tr>';
    document.getElementById('stack-list').innerHTML = '<div class="empty-state">No execution trace</div>';
    document.getElementById('storage-grid').innerHTML = '<div class="empty-state">Storage untouched</div>';
}

function renderTraceTable(trace) {
    const tbody = document.getElementById('trace-table-body');
    tbody.innerHTML = '';

    if (!trace || !trace.length) {
        tbody.innerHTML = '<tr><td colspan="5" style="text-align:center;color:var(--text-muted);padding:2rem;">No instructions executed.</td></tr>';
        return;
    }

    trace.forEach((step, idx) => {
        const tr = document.createElement('tr');
        tr.id = `trace-row-${idx}`;
        tr.addEventListener('click', () => {
            if (isPlaying) togglePlay();
            jumpToStep(idx);
        });

        const pcHex = `0x${step.pc.toString(16).padStart(4, '0')}`;
        let opcodeClass = 'opcode-badge';
        if (step.opcode.includes('SSTORE') || step.opcode.includes('SLOAD')) opcodeClass += ' opcode-sstore';
        else if (step.opcode.includes('JUMP')) opcodeClass += ' opcode-jumpi';
        else if (step.opcode.includes('REVERT') || step.opcode.includes('INVALID')) opcodeClass += ' opcode-revert';

        const stackPreview = step.stack.length ? `[${step.stack.slice(0, 3).join(', ')}${step.stack.length > 3 ? ', ...' : ''}]` : '[]';

        tr.innerHTML = `
            <td>#${idx}</td>
            <td>${pcHex}</td>
            <td><span class="${opcodeClass}">${step.opcode}</span></td>
            <td>${step.gas_remaining.toLocaleString()}</td>
            <td style="color:var(--text-secondary)">${stackPreview}</td>
        `;
        tbody.appendChild(tr);
    });
}

function renderStorage(storage) {
    const grid = document.getElementById('storage-grid');
    grid.innerHTML = '';

    if (!storage || !storage.length) {
        grid.innerHTML = '<div class="empty-state">No storage slots written</div>';
        return;
    }

    storage.forEach(([key, val]) => {
        const item = document.createElement('div');
        item.className = 'storage-item';
        item.innerHTML = `
            <span style="color:var(--text-secondary)">Key: <strong style="color:var(--accent-cyan)">${key}</strong></span>
            <span>Val: <strong style="color:var(--accent-purple)">${val}</strong></span>
        `;
        grid.appendChild(item);
    });
}

function jumpToStep(index) {
    if (!currentExecutionResult || !currentExecutionResult.trace) return;
    const trace = currentExecutionResult.trace;

    if (index < -1) index = -1;
    if (index >= trace.length) index = trace.length - 1;
    currentStepIndex = index;

    // Update row highlighting
    document.querySelectorAll('.trace-table tr.active').forEach(r => r.classList.remove('active'));
    if (index >= 0) {
        const row = document.getElementById(`trace-row-${index}`);
        if (row) {
            row.classList.add('active');
            row.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
        }
    }

    // Update step indicator
    const total = trace.length;
    document.getElementById('step-indicator').textContent = index >= 0 ? `Step ${index + 1} of ${total}` : `Step 0 of ${total} (Initial State)`;

    // Enable/Disable buttons
    document.getElementById('btn-reset').disabled = index <= -1;
    document.getElementById('btn-prev').disabled = index <= -1;
    document.getElementById('btn-next').disabled = index >= total - 1;
    document.getElementById('btn-end').disabled = index >= total - 1;

    // Render stack at step index (or empty if -1)
    renderStackAtStep(index);
}

function renderStackAtStep(index) {
    const stackContainer = document.getElementById('stack-list');
    stackContainer.innerHTML = '';

    if (index < 0 || !currentExecutionResult || !currentExecutionResult.trace[index]) {
        stackContainer.innerHTML = '<div class="empty-state">Stack Empty (Initial State)</div>';
        return;
    }

    const step = currentExecutionResult.trace[index];
    if (!step.stack || !step.stack.length) {
        stackContainer.innerHTML = '<div class="empty-state">Stack Empty</div>';
        return;
    }

    step.stack.forEach((val, idx) => {
        const item = document.createElement('div');
        item.className = 'stack-item';
        item.innerHTML = `
            <span>${val}</span>
            <span class="stack-idx">top[${idx}]</span>
        `;
        stackContainer.appendChild(item);
    });
}

bootstrap();
