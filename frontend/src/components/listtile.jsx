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
                    onChange={
                        onChange ? onChange : (value) => console.log("Selected:", value)}
                />
            )}
        </div>
    );
}

export default ListTile;