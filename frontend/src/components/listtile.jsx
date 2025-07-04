import "../components/component.css";
import DropDown from './dropDown';

function ListTile({ leading, dropdownOptions, selected, onChange, downloadUrl }) {
    return (
        <div className="list-tile">
            <span className="list-tile-content">{leading}</span>
            {dropdownOptions && dropdownOptions.length > 0 && (
                <DropDown
                    options={dropdownOptions}
                    selected={selected}
                    onChange={onChange}
                />
            )}
        </div>
    );
}

export default ListTile;