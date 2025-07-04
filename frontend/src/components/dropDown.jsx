import "../components/component.css";

function DropDown({ options, selected, onChange }) {
    return (
        <select
            className="dropdown"
            value={selected}
            onChange={(e) => onChange(e.target.value)}
        >
            {options.map((option, index) => (
                <option key={index} value={option.value}>
                    {option.label}
                </option>
            ))}
        </select>
    );
}

export default DropDown;